<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('job_search_preferences', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->unique()->constrained()->cascadeOnDelete();
            $table->json('countries')->nullable();
            $table->json('titles')->nullable();
            $table->json('keywords')->nullable();
            $table->json('remote_types')->nullable();
            $table->json('employment_types')->nullable();
            $table->unsignedInteger('min_salary')->nullable();
            $table->string('salary_currency', 10)->nullable();
            $table->string('experience_level')->nullable();
            $table->json('industries')->nullable();
            $table->string('sponsorship_preference')->nullable();
            $table->unsignedTinyInteger('min_match_score')->default(0);
            $table->timestamps();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('job_search_preferences');
    }
};
