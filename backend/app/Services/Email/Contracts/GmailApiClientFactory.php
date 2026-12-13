<?php

namespace App\Services\Email\Contracts;

use App\Models\EmailAccountConnection;

interface GmailApiClientFactory
{
    public function forConnection(EmailAccountConnection $connection): GmailApiClient;
}
