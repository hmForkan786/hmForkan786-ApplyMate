<?php

namespace App\Services\Email;

use App\Models\EmailAccountConnection;
use App\Services\Email\Contracts\GmailApiClient as GmailApiClientContract;
use App\Services\Email\Contracts\GmailApiClientFactory as GmailApiClientFactoryContract;

class GmailApiClientFactory implements GmailApiClientFactoryContract
{
    public function forConnection(EmailAccountConnection $connection): GmailApiClientContract
    {
        return new GmailApiClient($connection);
    }
}
