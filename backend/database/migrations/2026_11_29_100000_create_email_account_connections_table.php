<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    /**
     * Per-user, read-only Gmail connection. OAuth tokens are stored encrypted;
     * no send/delete/modify scope is ever requested.
     */
    public function up(): void
    {
        Schema::create('email_account_connections', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('provider')->default('gmail');
            $table->string('email_address')->nullable();
            $table->string('status')->default('disconnected');
            $table->text('tokens')->nullable();
            $table->string('scope')->nullable();
            $table->string('history_id')->nullable();
            $table->timestamp('token_expires_at')->nullable();
            $table->timestamp('last_synced_at')->nullable();
            $table->text('last_error')->nullable();
            $table->timestamp('disconnected_at')->nullable();
            $table->timestamps();

            $table->unique(['user_id', 'provider']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('email_account_connections');
    }
};
