<?php

namespace App\Services;

use App\Models\JobImport;
use App\Models\SourceImportRow;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\File;
use ZipArchive;

/** Deterministic Excel/CSV source import with preview and explicit confirmation. */
class SourceImportService
{
    public const MAX_BYTES = 10485760;
    public const MAX_ROWS = 5000;
    public const MAX_UNCOMPRESSED = 52428800;

    public function validateUpload(UploadedFile $file): array
    {
        $extension = strtolower($file->getClientOriginalExtension());
        if (! in_array($extension, ['csv', 'xlsx'], true)) {
            return ['ok' => false, 'reason' => 'unsupported_extension'];
        }
        $mime = (string) $file->getMimeType();
        $expected = $extension === 'csv'
            ? ['text/csv', 'text/plain', 'application/csv', 'application/vnd.ms-excel']
            : ['application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', 'application/zip'];
        if (! in_array($mime, $expected, true)) {
            return ['ok' => false, 'reason' => 'invalid_mime'];
        }
        if ($file->getSize() > self::MAX_BYTES) {
            return ['ok' => false, 'reason' => 'file_too_large'];
        }

        return ['ok' => true, 'extension' => $extension];
    }

    /** @return array<string, mixed> */
    public function parse(UploadedFile $file, ?string $sheet = null): array
    {
        $check = $this->validateUpload($file);
        if (! $check['ok']) {
            return $check;
        }
        $rows = $check['extension'] === 'csv'
            ? $this->parseCsv($file->getRealPath())
            : $this->parseXlsx($file->getRealPath(), $sheet);
        if (isset($rows['ok']) && $rows['ok'] === false) {
            return $rows;
        }
        if (count($rows) > self::MAX_ROWS + 1) {
            return ['ok' => false, 'reason' => 'too_many_rows'];
        }

        return ['ok' => true, 'headers' => $this->mapHeaders($rows[0] ?? []), 'rows' => array_slice($rows, 1)];
    }

    /** @return array<string, mixed> */
    public function preview(int $userId, UploadedFile $file, ?string $sheet = null, array $manualMap = []): array
    {
        $parsed = $this->parse($file, $sheet);
        if (! $parsed['ok']) {
            return $parsed;
        }
        $headers = $manualMap !== [] ? $this->mapHeaders($parsed['headers'], $manualMap) : $parsed['headers'];
        $valid = [];
        $duplicates = [];
        $invalid = [];
        $seen = [];

        foreach ($parsed['rows'] as $index => $row) {
            $rowNumber = $index + 2;
            $raw = [];
            foreach ($headers as $column => $header) {
                $raw[$header] = $this->sanitizeCell($row[$column] ?? '');
            }
            $url = (string) ($raw['url'] ?? '');
            $name = (string) ($raw['name'] ?? '');
            $normalized = [
                'name' => $name,
                'canonical_url' => $this->canonicalUrl($url),
                'source_category' => $this->sanitizeCell($raw['category'] ?? ''),
                'country_or_region' => $this->sanitizeCell($raw['country'] ?? ''),
                'user_notes' => $this->sanitizeCell($raw['notes'] ?? ''),
                'priority' => is_numeric($raw['priority'] ?? null) ? (int) $raw['priority'] : 0,
            ];
            $entry = ['row' => $rowNumber, 'raw' => $raw, 'normalized' => $normalized];

            if ($normalized['canonical_url'] === null) {
                $invalid[] = $entry + ['reason' => 'invalid_or_missing_url'];
                continue;
            }
            if (isset($seen[$normalized['canonical_url']])) {
                $duplicates[] = $entry + ['reason' => 'duplicate_in_file', 'first_row' => $seen[$normalized['canonical_url']]];
                continue;
            }
            $seen[$normalized['canonical_url']] = $rowNumber;
            if (\App\Models\JobSource::where('user_id', $userId)->where('canonical_url', $normalized['canonical_url'])->exists()) {
                $duplicates[] = $entry + ['reason' => 'duplicate_existing_source'];
                continue;
            }
            $valid[] = $entry;
        }

        return [
            'ok' => true,
            'headers' => $headers,
            'valid' => $valid,
            'duplicates' => $duplicates,
            'invalid' => $invalid,
            'counts' => ['valid' => count($valid), 'duplicates' => count($duplicates), 'invalid' => count($invalid)],
        ];
    }

    /** @return array<string, mixed> */
    public function confirm(int $userId, JobImport $import, array $rows): array
    {
        $created = 0;
        foreach ($rows as $row) {
            $normalized = is_array($row['normalized'] ?? null) ? $row['normalized'] : [];
            if (empty($normalized['canonical_url'])) {
                continue;
            }
            if (\App\Models\JobSource::where('user_id', $userId)->where('canonical_url', $normalized['canonical_url'])->exists()) {
                continue;
            }
            \App\Models\JobSource::create([
                'user_id' => $userId,
                'name' => (string) ($normalized['name'] ?: parse_url($normalized['canonical_url'], PHP_URL_HOST) ?: 'Imported source'),
                'canonical_url' => $normalized['canonical_url'],
                'base_url' => $normalized['canonical_url'],
                'source_category' => $normalized['source_category'] ?: null,
                'country_or_region' => $normalized['country_or_region'] ?: null,
                'user_notes' => $normalized['user_notes'] ?: null,
                'priority' => (int) ($normalized['priority'] ?? 0),
                'discovery_method' => 'EXCEL_IMPORT',
                'verification_status' => 'UNVERIFIED',
                'lifecycle_status' => 'PENDING_REVIEW',
                'integration_method' => 'NONE',
            ]);
            SourceImportRow::create([
                'user_id' => $userId,
                'job_import_id' => $import->id,
                'row_number' => (int) ($row['row'] ?? 0),
                'status' => 'imported',
                'raw' => $row['raw'] ?? [],
                'normalized' => $normalized,
            ]);
            $created++;
        }
        $import->update(['status' => 'completed', 'imported_count' => $created, 'finished_at' => now()]);

        return ['created' => $created, 'import_id' => $import->id];
    }

    public function canonicalUrl(string $url): ?string
    {
        $url = trim($url);
        if ($url === '' || preg_match('#^https?://#i', $url) !== 1) {
            return null;
        }
        $parts = parse_url($url);
        if (! is_array($parts) || empty($parts['host'])) {
            return null;
        }
        parse_str((string) ($parts['query'] ?? ''), $query);
        $clean = array_filter($query, fn ($key) => ! str_starts_with(strtolower((string) $key), 'utm_'), ARRAY_FILTER_USE_KEY);
        $scheme = strtolower((string) $parts['scheme']);
        $host = strtolower((string) $parts['host']);
        $path = rtrim((string) ($parts['path'] ?? ''), '/');

        return $scheme . '://' . $host . $path . ($clean !== [] ? '?' . http_build_query($clean) : '');
    }

    public function sanitizeCell(mixed $value): string
    {
        $value = trim((string) $value);
        if ($value !== '' && in_array($value[0], ['=', '+', '-', '@', "\t", "\r"], true)) {
            return "'" . $value;
        }

        return $value;
    }

    /** @return list<string> */
    private function parseCsv(string $path): array
    {
        $handle = fopen($path, 'rb');
        if ($handle === false) {
            return [['ok' => false, 'reason' => 'unreadable_file']];
        }
        $delimiter = $this->detectCsvDelimiter($handle);
        $rows = [];
        while (($row = fgetcsv($handle, null, $delimiter, '"', '')) !== false && count($rows) <= self::MAX_ROWS + 1) {
            $cells = array_map(fn ($cell) => (string) $cell, $row);
            if ($rows === [] && isset($cells[0])) {
                // Excel's "CSV UTF-8" export prefixes the first header with a BOM.
                $cells[0] = preg_replace('/^\xEF\xBB\xBF/', '', $cells[0]) ?? $cells[0];
            }
            $rows[] = $cells;
        }
        fclose($handle);

        return $rows;
    }

    /** @param resource $handle */
    private function detectCsvDelimiter($handle): string
    {
        $line = fgets($handle);
        rewind($handle);
        if (! is_string($line)) {
            return ',';
        }
        $counts = [
            ',' => substr_count($line, ','),
            ';' => substr_count($line, ';'),
            "\t" => substr_count($line, "\t"),
        ];
        arsort($counts);
        $delimiter = array_key_first($counts);

        return is_string($delimiter) && $counts[$delimiter] > 0 ? $delimiter : ',';
    }

    /** @return array<int, array<int, string>>|array<string, mixed> */
    private function parseXlsx(string $path, ?string $sheet): array
    {
        $zip = new ZipArchive();
        if ($zip->open($path) !== true) {
            return ['ok' => false, 'reason' => 'unreadable_xlsx'];
        }
        $total = 0;
        for ($i = 0; $i < $zip->numFiles; $i++) {
            $stat = $zip->statIndex($i);
            $total += (int) ($stat['size'] ?? 0);
        }
        if ($total > self::MAX_UNCOMPRESSED) {
            $zip->close();

            return ['ok' => false, 'reason' => 'zip_bomb_suspected'];
        }
        $shared = [];
        $sharedXml = $zip->getFromName('xl/sharedStrings.xml');
        if (is_string($sharedXml)) {
            $xml = @simplexml_load_string($sharedXml, 'SimpleXMLElement', LIBXML_NONET);
            if ($xml !== false) {
                foreach ($xml->si as $si) {
                    $shared[] = $this->xlsxNodeText($si);
                }
            }
        }
        $resolved = $this->resolveSheetPath($zip, $sheet);
        if (! $resolved['ok']) {
            $zip->close();

            return $resolved;
        }
        $sheetXml = $zip->getFromName($resolved['path']);
        $zip->close();
        if (! is_string($sheetXml)) {
            return ['ok' => false, 'reason' => 'sheet_missing'];
        }
        $xml = @simplexml_load_string($sheetXml, 'SimpleXMLElement', LIBXML_NONET);
        if ($xml === false) {
            return ['ok' => false, 'reason' => 'invalid_xlsx_xml'];
        }
        $rows = [];
        foreach ($xml->sheetData->row as $row) {
            $cells = [];
            foreach ($row->c as $cell) {
                $ref = (string) $cell['r'];
                $col = preg_replace('/[^A-Z]/', '', $ref) ?: 'A';
                $index = 0;
                foreach (str_split($col) as $char) {
                    $index = $index * 26 + (ord($char) - 64);
                }
                $type = (string) ($cell['t'] ?? '');
                if ($type === 's' && isset($shared[(int) ($cell->v ?? '')])) {
                    $value = $shared[(int) $cell->v];
                } elseif ($type === 'inlineStr') {
                    $value = isset($cell->is) ? $this->xlsxNodeText($cell->is) : '';
                } else {
                    $value = (string) ($cell->v ?? '');
                }
                $cells[$index - 1] = $value;
            }
            ksort($cells);
            $rows[] = array_values($cells);
        }

        return $rows;
    }

    /** Concatenates plain and rich-text runs from a shared/inline string node. */
    private function xlsxNodeText(\SimpleXMLElement $node): string
    {
        $text = '';
        foreach ($node->children() as $child) {
            $name = $child->getName();
            if ($name === 't') {
                $text .= (string) $child;
            } elseif ($name === 'r') {
                foreach ($child->children() as $runChild) {
                    if ($runChild->getName() === 't') {
                        $text .= (string) $runChild;
                    }
                }
            }
        }

        return $text;
    }

    /** @return array{ok: bool, path?: string, reason?: string} */
    private function resolveSheetPath(ZipArchive $zip, ?string $sheet): array
    {
        $requested = trim((string) $sheet);
        if ($requested !== '') {
            $clean = ltrim(str_replace('\\', '/', $requested), '/');
            $candidates = [$clean];
            if (! str_starts_with($clean, 'xl/')) {
                $candidates[] = 'xl/' . $clean;
            }
            foreach ($candidates as $candidate) {
                if (str_contains($candidate, '/') && $zip->locateName($candidate) !== false) {
                    return ['ok' => true, 'path' => $candidate];
                }
            }
        }

        $workbook = $this->workbookSheets($zip);
        if ($workbook['ok']) {
            $sheets = $workbook['sheets'];
            if ($requested !== '') {
                foreach ($sheets as $entry) {
                    if (mb_strtolower(trim($entry['name'])) === mb_strtolower($requested)) {
                        return ['ok' => true, 'path' => $entry['path']];
                    }
                }

                return ['ok' => false, 'reason' => 'sheet_not_found'];
            }
            if ($sheets !== []) {
                return ['ok' => true, 'path' => $sheets[0]['path']];
            }
        } elseif ($requested !== '') {
            return $workbook;
        }

        if ($requested !== '') {
            return ['ok' => false, 'reason' => 'sheet_not_found'];
        }

        return ['ok' => true, 'path' => 'xl/worksheets/sheet1.xml'];
    }

    /** @return array{ok: bool, sheets?: list<array{name: string, path: string}>, reason?: string} */
    private function workbookSheets(ZipArchive $zip): array
    {
        $workbookXml = $zip->getFromName('xl/workbook.xml');
        if (! is_string($workbookXml)) {
            return ['ok' => false, 'reason' => 'sheet_missing'];
        }
        $workbook = @simplexml_load_string($workbookXml, 'SimpleXMLElement', LIBXML_NONET);
        if ($workbook === false) {
            return ['ok' => false, 'reason' => 'invalid_xlsx_xml'];
        }
        $targets = [];
        $relsXml = $zip->getFromName('xl/_rels/workbook.xml.rels');
        if (is_string($relsXml)) {
            $rels = @simplexml_load_string($relsXml, 'SimpleXMLElement', LIBXML_NONET);
            if ($rels === false) {
                return ['ok' => false, 'reason' => 'invalid_xlsx_xml'];
            }
            foreach ($rels->Relationship as $rel) {
                $id = (string) ($rel['Id'] ?? '');
                $target = (string) ($rel['Target'] ?? '');
                if ($id !== '' && $target !== '') {
                    $targets[$id] = $this->normalizeXlsxTarget($target);
                }
            }
        }
        $sheets = [];
        if (isset($workbook->sheets->sheet)) {
            foreach ($workbook->sheets->sheet as $sheetNode) {
                $name = (string) ($sheetNode['name'] ?? '');
                $attributes = $sheetNode->attributes(
                    'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
                );
                $rid = $attributes !== null ? (string) ($attributes['id'] ?? '') : '';
                $path = $targets[$rid] ?? '';
                if ($path !== '') {
                    $sheets[] = ['name' => $name, 'path' => $path];
                }
            }
        }

        return ['ok' => true, 'sheets' => $sheets];
    }

    private function normalizeXlsxTarget(string $target): string
    {
        $target = str_replace('\\', '/', trim($target));
        if ($target === '') {
            return '';
        }
        if (str_starts_with($target, '/')) {
            return ltrim($target, '/');
        }
        $parts = [];
        foreach (explode('/', 'xl/' . $target) as $segment) {
            if ($segment === '' || $segment === '.') {
                continue;
            }
            if ($segment === '..') {
                array_pop($parts);
                continue;
            }
            $parts[] = $segment;
        }

        return implode('/', $parts);
    }

    /** @return list<string> */
    private function mapHeaders(array $headers, array $manual = []): array
    {
        $aliases = [
            'name' => ['website name', 'name', 'website', 'site'],
            'url' => ['url', 'website url', 'domain', 'link', 'site url'],
            'category' => ['category', 'source category', 'type'],
            'country' => ['country', 'region', 'country or region'],
            'notes' => ['notes', 'description', 'user notes'],
            'priority' => ['priority', 'rank'],
        ];
        $mapped = [];
        foreach ($headers as $index => $header) {
            $key = $manual[$index] ?? null;
            if (! is_string($key) || ! isset($aliases[$key])) {
                foreach ($aliases as $canonical => $names) {
                    if (in_array(mb_strtolower(trim((string) $header)), $names, true)) {
                        $key = $canonical;
                        break;
                    }
                }
            }
            $mapped[$index] = $key ?: 'ignored';
        }

        return $mapped;
    }

    public function templateCsv(): string
    {
        return "Website Name,Website URL,Category,Country,Notes,Priority\n"
            . "Example Source,https://example.com/jobs,Aggregator,GLOBAL,Optional note,1\n";
    }

    /** @param list<list<string>> $rows @return string binary XLSX content */
    public function xlsx(array $rows, string $tempPath): string
    {
        $shared = [];
        $sheetRows = '';
        foreach ($rows as $rowIndex => $row) {
            $cells = '';
            foreach (array_values($row) as $colIndex => $value) {
                $value = $this->sanitizeCell((string) $value);
                $shared[] = $value;
                $index = count($shared) - 1;
                $reference = $this->columnName($colIndex + 1) . ($rowIndex + 1);
                $cells .= '<c r="' . $reference . '" t="s"><v>' . $index . '</v></c>';
            }
            $sheetRows .= '<row r="' . ($rowIndex + 1) . '">' . $cells . '</row>';
        }
        $sharedXml = '<?xml version="1.0" encoding="UTF-8"?>'
            . '<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" count="'
            . count($shared) . '" uniqueCount="' . count($shared) . '">';
        foreach ($shared as $value) {
            $sharedXml .= '<si><t>' . htmlspecialchars($value, ENT_XML1 | ENT_QUOTES, 'UTF-8') . '</t></si>';
        }
        $sharedXml .= '</sst>';

        $zip = new ZipArchive();
        if ($zip->open($tempPath, ZipArchive::CREATE | ZipArchive::OVERWRITE) !== true) {
            throw new \RuntimeException('Could not create XLSX document.');
        }
        $zip->addFromString('[Content_Types].xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
            . '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
            . '<Default Extension="xml" ContentType="application/xml"/>'
            . '<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>'
            . '<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>'
            . '<Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/>'
            . '</Types>');
        $zip->addFromString('_rels/.rels', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            . '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>'
            . '</Relationships>');
        $zip->addFromString('xl/workbook.xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" '
            . 'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">'
            . '<sheets><sheet name="Sources" sheetId="1" r:id="rId1"/></sheets></workbook>');
        $zip->addFromString('xl/_rels/workbook.xml.rels', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            . '<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>'
            . '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/sharedStrings" Target="sharedStrings.xml"/>'
            . '</Relationships>');
        $zip->addFromString('xl/sharedStrings.xml', $sharedXml);
        $zip->addFromString('xl/worksheets/sheet1.xml', '<?xml version="1.0" encoding="UTF-8"?>'
            . '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
            . '<sheetData>' . $sheetRows . '</sheetData></worksheet>');
        $zip->close();

        return (string) file_get_contents($tempPath);
    }

    public function templateXlsx(string $tempPath): string
    {
        return $this->xlsx([
            ['Website Name', 'Website URL', 'Category', 'Country', 'Notes', 'Priority'],
            ['Example Source', 'https://example.com/jobs', 'Aggregator', 'GLOBAL', 'Optional note', '1'],
        ], $tempPath);
    }

    public function reportXlsx(array $preview, string $tempPath): string
    {
        $rows = [['row', 'status', 'reason', 'url', 'name']];
        foreach (['valid', 'duplicates', 'invalid'] as $status) {
            foreach ($preview[$status] ?? [] as $entry) {
                $rows[] = [
                    (string) ($entry['row'] ?? ''),
                    $status,
                    (string) ($entry['reason'] ?? ''),
                    (string) ($entry['normalized']['canonical_url'] ?? ''),
                    (string) ($entry['normalized']['name'] ?? ''),
                ];
            }
        }

        return $this->xlsx($rows, $tempPath);
    }

    private function columnName(int $index): string
    {
        $name = '';
        while ($index > 0) {
            $index--;
            $name = chr(65 + ($index % 26)) . $name;
            $index = intdiv($index, 26);
        }

        return $name;
    }

    public function csvReport(array $preview): string
    {
        $lines = ["row,status,reason,url,name"];
        foreach (['valid', 'duplicates', 'invalid'] as $status) {
            foreach ($preview[$status] ?? [] as $entry) {
                $lines[] = implode(',', [
                    (int) ($entry['row'] ?? 0),
                    $status,
                    $this->sanitizeCell((string) ($entry['reason'] ?? '')),
                    $this->sanitizeCell((string) ($entry['normalized']['canonical_url'] ?? '')),
                    $this->sanitizeCell((string) ($entry['normalized']['name'] ?? '')),
                ]);
            }
        }

        return implode("\n", $lines) . "\n";
    }
}
