<?php

namespace App\Services\Email;

use App\Models\Application;
use App\Models\EmailMessage;
use Illuminate\Support\Collection;

/**
 * Associates a message with an application only when the evidence is explicit.
 * Ambiguous matches are left unassociated for the user to decide.
 */
class EmailAssociationService
{
    public function associate(EmailMessage $message): ?Application
    {
        if ($message->application_id !== null) {
            return Application::find($message->application_id);
        }

        $haystack = mb_strtolower((string) $message->subject . ' ' . (string) $message->snippet);
        if (trim($haystack) === '') {
            return null;
        }

        $applications = Application::where('user_id', $message->user_id)
            ->with('jobListing')
            ->get();

        $matches = $applications->filter(function (Application $application) use ($haystack): bool {
            $company = mb_strtolower((string) ($application->jobListing?->company_name ?? ''));
            if ($company === '' || mb_strlen($company) < 3) {
                return false;
            }

            return str_contains($haystack, $company);
        });

        if ($matches->count() !== 1) {
            return null;
        }

        $application = $matches->first();
        $message->update(['application_id' => $application->id]);

        return $application;
    }

    /**
     * @return Collection<int, Application>
     */
    public function candidates(EmailMessage $message): Collection
    {
        return Application::where('user_id', $message->user_id)->with('jobListing')->get();
    }
}
