<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    /**
     * Gmail message metadata only. Full bodies are never stored by default.
     */
    public function up(): void
    {
        Schema::create('email_messages', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('email_account_connection_id')->constrained()->cascadeOnDelete();
            $table->foreignId('application_id')->nullable()->constrained()->nullOnDelete();
            $table->string('gmail_message_id');
            $table->string('thread_id')->nullable();
            $table->string('subject')->nullable();
            $table->string('sender_email')->nullable();
            $table->string('sender_name')->nullable();
            $table->text('snippet')->nullable();
            $table->timestamp('received_at')->nullable();
            $table->string('category')->default('UNKNOWN');
            $table->float('confidence')->default(0);
            $table->text('explanation')->nullable();
            $table->string('classification_source')->default('rules');
            $table->boolean('user_corrected')->default(false);
            $table->string('user_category')->nullable();
            $table->timestamp('classified_at')->nullable();
            $table->json('metadata')->nullable();
            $table->timestamps();

            $table->unique(['email_account_connection_id', 'gmail_message_id'], 'email_messages_account_gmail_id_unique');
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('email_messages');
    }
};
