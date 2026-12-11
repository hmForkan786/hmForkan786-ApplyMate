<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('job_sources', function (Blueprint $table) {
            $table->id();
            $table->string('name');
            $table->string('type')->nullable();
            $table->string('base_url')->nullable();
            $table->timestamps();
        });

        Schema::create('job_listings', function (Blueprint $table) {
            $table->id();
            $table->foreignId('job_source_id')->nullable()->constrained('job_sources')->nullOnDelete();
            $table->string('company_name');
            $table->string('company_website')->nullable();
            $table->string('title');
            $table->string('location')->nullable();
            $table->string('country', 80)->nullable();
            $table->enum('remote_type', ['remote', 'on_site', 'hybrid'])->nullable();
            $table->string('employment_type')->nullable();
            $table->unsignedInteger('salary_min')->nullable();
            $table->unsignedInteger('salary_max')->nullable();
            $table->string('salary_currency', 10)->nullable();
            $table->string('salary_period')->nullable();
            $table->text('description');
            $table->text('requirements')->nullable();
            $table->date('application_deadline')->nullable();
            $table->string('source_url')->nullable();
            $table->string('url_hash', 64)->nullable()->index();
            $table->string('external_id')->nullable();
            $table->enum('sponsorship_status', ['supported', 'unavailable', 'unknown'])->default('unknown');
            $table->timestamp('posted_at')->nullable();
            $table->timestamps();

            $table->index(['job_source_id', 'external_id']);
            $table->index(['title', 'company_name']);
        });

        Schema::create('saved_jobs', function (Blueprint $table) {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_listing_id')->constrained('job_listings')->cascadeOnDelete();
            $table->timestamps();
            $table->unique(['user_id', 'job_listing_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('saved_jobs');
        Schema::dropIfExists('job_listings');
        Schema::dropIfExists('job_sources');
    }
};
