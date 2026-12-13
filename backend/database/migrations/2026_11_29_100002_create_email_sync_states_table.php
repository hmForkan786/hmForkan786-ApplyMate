<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('email_sync_states', function (Blueprint $table) {
            $table->id();
            $table->foreignId('email_account_connection_id')->constrained()->cascadeOnDelete();
            $table->string('status')->default('idle');
            $table->timestamp('last_attempt_at')->nullable();
            $table->timestamp('last_success_at')->nullable();
            $table->text('last_error')->nullable();
            $table->string('last_history_id')->nullable();
            $table->unsignedInteger('messages_imported')->default(0);
            $table->unsignedInteger('messages_skipped')->default(0);
            $table->timestamp('rate_limited_until')->nullable();
            $table->timestamps();

            $table->unique('email_account_connection_id');
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('email_sync_states');
    }
};
