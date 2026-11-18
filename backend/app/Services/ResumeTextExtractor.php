<?php

namespace App\Services;

use PhpOffice\PhpWord\IOFactory as PhpWordFactory;
use Smalot\PdfParser\Parser as PdfParser;

class ResumeTextExtractor
{
    /**
     * Extract plain text from a stored resume file.
     *
     * @throws \RuntimeException when the document cannot be read.
     */
    public function extract(string $absolutePath, string $mimeType): string
    {
        if (! is_file($absolutePath)) {
            throw new \RuntimeException('Resume file not found.');
        }

        try {
            return match (true) {
                str_contains($mimeType, 'pdf') => $this->extractPdf($absolutePath),
                str_contains($mimeType, 'wordprocessingml') || str_ends_with(strtolower($absolutePath), '.docx')
                    => $this->extractDocx($absolutePath),
                default => throw new \RuntimeException('Unsupported resume type.'),
            };
        } catch (\Throwable $e) {
            throw new \RuntimeException('Resume text could not be extracted.');
        }
    }

    private function extractPdf(string $path): string
    {
        $parser = new PdfParser();
        $pdf = $parser->parseFile($path);

        return trim($pdf->getText());
    }

    private function extractDocx(string $path): string
    {
        $document = PhpWordFactory::load($path);
        $text = '';

        foreach ($document->getSections() as $section) {
            foreach ($section->getElements() as $element) {
                $text .= $this->elementText($element) . "\n";
            }
        }

        return trim($text);
    }

    private function elementText($element): string
    {
        if (method_exists($element, 'getText')) {
            return (string) $element->getText();
        }

        if (method_exists($element, 'getElements')) {
            $out = '';
            foreach ($element->getElements() as $child) {
                $out .= $this->elementText($child) . ' ';
            }

            return trim($out);
        }

        return '';
    }
}
