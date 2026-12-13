<?php

namespace App\Services;

use App\Models\Application;
use App\Models\Notification;
use App\Models\User;

class NotificationService
{
    /**
     * Generate in-app notifications from existing application dates.
     * Safe to run repeatedly; dedup_key prevents duplicates.
     */
    public function generateForUser(User $user): int
    {
        $count = 0;
        $today = now()->startOfDay();

        foreach ($user->applications()->with('jobListing')->get() as $app) {
            // Upcoming interviews (within 3 days)
            if ($app->interview_date && $app->interview_date->isFuture() && $app->interview_date->lte(now()->addDays(3))) {
                $key = 'interview_upcoming_' . $app->id . '_' . $app->interview_date->toDateString();
                $count += $this->create($user, 'interview_upcoming', 'Upcoming interview', 'Interview for ' . ($app->jobListing?->title ?? 'application') . ' on ' . $app->interview_date->toDateString() . '.', $app->id, $key);
            }
            // Upcoming follow-ups (within 3 days)
            if ($app->follow_up_date && $app->follow_up_date->between($today, now()->addDays(3))) {
                $key = 'followup_upcoming_' . $app->id . '_' . $app->follow_up_date->toDateString();
                $count += $this->create($user, 'followup_upcoming', 'Follow-up due', 'Follow up on ' . ($app->jobListing?->title ?? 'application') . ' by ' . $app->follow_up_date->toDateString() . '.', $app->id, $key);
            }
            // Overdue follow-ups
            if ($app->follow_up_date && $app->follow_up_date->lt($today)) {
                $key = 'followup_overdue_' . $app->id . '_' . $app->follow_up_date->toDateString();
                $count += $this->create($user, 'followup_overdue', 'Overdue follow-up', 'Follow-up for ' . ($app->jobListing?->title ?? 'application') . ' is overdue (' . $app->follow_up_date->toDateString() . ').', $app->id, $key);
            }

            // User-set reminders.
            if ($app->reminder_at) {
                if ($app->reminder_at->between(now(), now()->addDays(3))) {
                    $key = 'reminder_upcoming_' . $app->id . '_' . $app->reminder_at->toDateString();
                    $count += $this->create($user, 'reminder_upcoming', 'Reminder due soon', 'Reminder for ' . ($app->jobListing?->title ?? 'application') . ' on ' . $app->reminder_at->toDateString() . '.', $app->id, $key);
                } elseif ($app->reminder_at->lt($today)) {
                    $key = 'reminder_overdue_' . $app->id . '_' . $app->reminder_at->toDateString();
                    $count += $this->create($user, 'reminder_overdue', 'Overdue reminder', 'Reminder for ' . ($app->jobListing?->title ?? 'application') . ' was due on ' . $app->reminder_at->toDateString() . '.', $app->id, $key);
                }
            }
        }

        return $count;
    }

    public function generateAll(): int
    {
        $total = 0;
        foreach (User::all() as $user) {
            $total += $this->generateForUser($user);
        }

        return $total;
    }

    private function create(User $user, string $type, string $title, string $message, ?int $applicationId, string $dedupKey): int
    {
        try {
            Notification::create([
                'user_id' => $user->id,
                'type' => $type,
                'title' => $title,
                'message' => $message,
                'application_id' => $applicationId,
                'dedup_key' => $dedupKey,
            ]);

            return 1;
        } catch (\Illuminate\Database\UniqueConstraintViolationException $e) {
            return 0;
        }
    }
}
