<?php

namespace App\Services;

use App\Models\Application;
use App\Models\ApplicationPreparation;
use Dompdf\Dompdf;
use PhpOffice\PhpWord\IOFactory as PhpWordIOFactory;
use PhpOffice\PhpWord\PhpWord;

class DocumentExportService
{
    /**
     * Build a cover letter DOCX and return its binary content.
     */
    public function coverLetterDocx(Application $application): string
    {
        $prep = $this->preparation($application);
        $content = $prep?->content ?? [];
        $job = $application->jobListing;
        $user = $application->user;

        $phpWord = new PhpWord();
        $section = $phpWord->addSection();

        $section->addText($user->name, ['bold' => true, 'size' => 14]);
        if ($user->profile?->location) {
            $section->addText($user->profile->location, ['size' => 10, 'color' => '666666']);
        }
        $section->addTextBreak(1);

        if ($job) {
            $section->addText($job->company_name, ['bold' => true]);
            if ($job->location) {
                $section->addText($job->location, ['size' => 10]);
            }
            $section->addTextBreak(1);
        }

        $section->addText('Dear Hiring Manager,', ['size' => 11]);
        $section->addTextBreak(1);

        $body = $content['cover_letter'] ?? '';
        foreach (preg_split('/\n{2,}/', $body) as $para) {
            $para = trim($para);
            if ($para !== '') {
                $section->addText($para, ['size' => 11]);
                $section->addTextBreak(1);
            }
        }

        $section->addText('Sincerely,', ['size' => 11]);
        $section->addText($user->name, ['size' => 11]);

        $tmp = tempnam(sys_get_temp_dir(), 'cl');
        $writer = PhpWordIOFactory::createWriter($phpWord, 'Word2007');
        $writer->save($tmp);
        $binary = file_get_contents($tmp);
        @unlink($tmp);

        return $binary;
    }

    /**
     * Build a tailored resume DOCX.
     */
    public function resumeDocx(Application $application): string
    {
        $prep = $this->preparation($application);
        $content = $prep?->content ?? [];
        $user = $application->user;
        $profile = $user->profile;

        $phpWord = new PhpWord();
        $section = $phpWord->addSection();

        $section->addText($user->name, ['bold' => true, 'size' => 16]);
        if ($profile?->location || $profile?->email) {
            $section->addText(implode(' | ', array_filter([$profile?->location, $user->email, $profile?->phone])), ['size' => 10, 'color' => '666666']);
        }
        $section->addTextBreak(1);

        $summary = $content['summary'] ?? ($profile?->summary ?? '');
        if ($summary) {
            $section->addText('Professional Summary', ['bold' => true, 'size' => 12]);
            $section->addText($summary, ['size' => 11]);
            $section->addTextBreak(1);
        }

        $skills = $content['skills_to_highlight'] ?? ($profile?->skills ?? []);
        if (! empty($skills)) {
            $section->addText('Skills', ['bold' => true, 'size' => 12]);
            $section->addText(implode(', ', $skills), ['size' => 11]);
            $section->addTextBreak(1);
        }

        $bullets = $content['experience_bullets'] ?? [];
        if (! empty($bullets)) {
            $section->addText('Experience Highlights', ['bold' => true, 'size' => 12]);
            foreach ($bullets as $b) {
                $section->addListItem($b, 0, ['size' => 11]);
            }
            $section->addTextBreak(1);
        }

        if (! empty($user->experiences)) {
            $section->addText('Work Experience', ['bold' => true, 'size' => 12]);
            foreach ($user->experiences as $exp) {
                $section->addText($exp->title . ' — ' . $exp->company, ['bold' => true, 'size' => 11]);
                $section->addText($exp->start_date . ' – ' . ($exp->is_current ? 'Present' : $exp->end_date), ['size' => 9, 'color' => '666666']);
                if ($exp->description) {
                    $section->addText($exp->description, ['size' => 10]);
                }
                $section->addTextBreak(0.5);
            }
        }

        if (! empty($user->educations)) {
            $section->addText('Education', ['bold' => true, 'size' => 12]);
            foreach ($user->educations as $edu) {
                $section->addText($edu->degree . ' — ' . $edu->institution, ['bold' => true, 'size' => 11]);
                if ($edu->field_of_study) {
                    $section->addText($edu->field_of_study, ['size' => 10]);
                }
            }
        }

        $section->addTextBreak(1);
        $section->addText('Generated draft — review before use.', ['italic' => true, 'size' => 9, 'color' => '999999']);

        $tmp = tempnam(sys_get_temp_dir(), 'rs');
        $writer = PhpWordIOFactory::createWriter($phpWord, 'Word2007');
        $writer->save($tmp);
        $binary = file_get_contents($tmp);
        @unlink($tmp);

        return $binary;
    }

    /**
     * Render HTML to PDF via Dompdf.
     */
    public function htmlToPdf(string $html): string
    {
        $dompdf = new Dompdf();
        $dompdf->loadHtml($html);
        $dompdf->setPaper('A4', 'portrait');
        $dompdf->render();

        return $dompdf->output();
    }

    public function coverLetterPdf(Application $application): string
    {
        $prep = $this->preparation($application);
        $content = $prep?->content ?? [];
        $job = $application->jobListing;
        $user = $application->user;

        $body = nl2br(e($content['cover_letter'] ?? ''));
        $html = '<html><body style="font-family: DejaVu Sans, sans-serif; font-size: 11pt; margin: 40px;">'
            . '<h2>' . e($user->name) . '</h2>'
            . ($user->profile?->location ? '<p style="color:#666">' . e($user->profile->location) . '</p>' : '')
            . '<br>'
            . ($job ? '<p><strong>' . e($job->company_name) . '</strong><br>' . e($job->location ?? '') . '</p><br>' : '')
            . '<p>Dear Hiring Manager,</p>'
            . '<p>' . $body . '</p>'
            . '<p>Sincerely,<br>' . e($user->name) . '</p>'
            . '<hr><p style="font-size:9pt;color:#999;font-style:italic">Generated draft — review before use.</p>'
            . '</body></html>';

        return $this->htmlToPdf($html);
    }

    public function resumePdf(Application $application): string
    {
        $prep = $this->preparation($application);
        $content = $prep?->content ?? [];
        $user = $application->user;
        $profile = $user->profile;

        $skills = implode(', ', $content['skills_to_highlight'] ?? ($profile?->skills ?? []));
        $bullets = '';
        foreach ($content['experience_bullets'] ?? [] as $b) {
            $bullets .= '<li>' . e($b) . '</li>';
        }
        $summary = e($content['summary'] ?? ($profile?->summary ?? ''));

        $html = '<html><body style="font-family: DejaVu Sans, sans-serif; font-size: 11pt; margin: 40px;">'
            . '<h1>' . e($user->name) . '</h1>'
            . '<p style="color:#666">' . e(implode(' | ', array_filter([$profile?->location, $user->email, $profile?->phone]))) . '</p>'
            . ($summary ? '<h3>Professional Summary</h3><p>' . $summary . '</p>' : '')
            . ($skills ? '<h3>Skills</h3><p>' . e($skills) . '</p>' : '')
            . ($bullets ? '<h3>Experience Highlights</h3><ul>' . $bullets . '</ul>' : '')
            . '<hr><p style="font-size:9pt;color:#999;font-style:italic">Generated draft — review before use.</p>'
            . '</body></html>';

        return $this->htmlToPdf($html);
    }

    private function preparation(Application $application): ?ApplicationPreparation
    {
        return ApplicationPreparation::where('application_id', $application->id)->first();
    }
}
