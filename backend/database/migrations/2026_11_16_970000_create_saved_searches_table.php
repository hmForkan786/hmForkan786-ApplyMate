<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('saved_searches', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('name');
            // Validated, structured discovery criteria (filters/sort) as JSON.
            $table->json('criteria')->nullable();
            $table->boolean('alerts_enabled')->default(false);
            // Minimum minutes between alert runs for this search (configurable).
            $table->unsignedInteger('alert_frequency_minutes')->default(1440);
            // Watermark: only jobs created after this time are considered "new".
            $table->timestamp('last_alerted_at')->nullable();
            $table->timestamps();

            $table->unique(['user_id', 'name']);
            $table->index(['alerts_enabled', 'last_alerted_at']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('saved_searches');
    }
};
