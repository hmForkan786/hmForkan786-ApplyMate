<?php

namespace App\Services\Email;

use App\Models\EmailMessage;

/**
 * Deterministic, explainable email classification.
 *
 * No AI call is required for ordinary classification. Rules are conservative:
 * a low-confidence result is UNKNOWN, never a confirmed category. The original
 * subject/snippet and matched evidence are always stored for user review.
 */
class EmailClassificationService
{
    /** Conservative minimum for a non-UNKNOWN result. */
    private const CONFIDENCE_THRESHOLD = 0.55;

    /**
     * @return array{category:string,confidence:float,explanation:string}
     */
    public function classify(string $subject, string $snippet, string $senderEmail = ''): array
    {
        $text = mb_strtolower($subject . ' ' . $snippet);
        $rules = [
            'INTERVIEW_INVITATION' => [
                'interview', 'interview invitation', 'schedule an interview', 'scheduling', 'call invitation', 'onsite', 'video interview',
            ],
            'REJECTION' => [
                'unfortunately', 'not moving forward', 'cannot move forward', 'regret to inform', 'unsuccessful', 'not selected', 'position has been filled',
            ],
            'JOB_OFFER' => [
                'offer letter', 'pleased to offer', 'we would like to offer', 'congratulations on your offer', 'employment offer', 'offer of employment',
            ],
            'ASSESSMENT' => [
                'assessment', 'technical test', 'take-home', 'coding challenge', 'online test', ' aptitude test',
            ],
            'FOLLOW_UP_REQUEST' => [
                'follow up', 'following up', 'check in', 'status update', 'any updates', 'reaching out again',
            ],
            'APPLICATION_CONFIRMATION' => [
                'we have received your application', 'application received', 'thank you for applying', 'application confirmation', 'your application has been submitted',
            ],
        ];

        $bestCategory = 'OTHER';
        $bestScore = 0.0;
        $bestEvidence = '';

        foreach ($rules as $category => $phrases) {
            foreach ($phrases as $phrase) {
                if (str_contains($text, trim($phrase))) {
                    // Longer, more specific phrases carry more weight.
                    $score = min(0.95, 0.55 + (mb_strlen(trim($phrase)) / 100));
                    if ($score > $bestScore) {
                        $bestScore = $score;
                        $bestCategory = $category;
                        $bestEvidence = trim($phrase);
                    }
                }
            }
        }

        if ($bestScore < self::CONFIDENCE_THRESHOLD) {
            return [
                'category' => 'UNKNOWN',
                'confidence' => round($bestScore, 2),
                'explanation' => 'No sufficiently specific job-related phrase was found. Review manually.',
            ];
        }

        return [
            'category' => $bestCategory,
            'confidence' => round($bestScore, 2),
            'explanation' => 'Matched phrase: "' . $bestEvidence . '" in subject/snippet.',
        ];
    }

    public function apply(EmailMessage $message): void
    {
        $subject = (string) ($message->subject ?? '');
        $snippet = (string) ($message->snippet ?? '');
        $sender = (string) ($message->sender_email ?? '');

        $result = $this->classify($subject, $snippet, $sender);
        $message->update([
            'category' => $result['category'],
            'confidence' => $result['confidence'],
            'explanation' => $result['explanation'],
            'classification_source' => 'rules',
            'classified_at' => now(),
        ]);
    }
}
