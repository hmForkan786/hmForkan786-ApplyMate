<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('profiles', function (Blueprint $table): void {
            $table->string('headline', 255)->nullable()->after('summary');
            $table->json('preferred_locations')->nullable();
            $table->string('linkedin_url', 500)->nullable();
            $table->string('portfolio_url', 500)->nullable();
            $table->string('website_url', 500)->nullable();
            $table->json('work_authorization')->nullable();
            $table->boolean('relocation_willing')->default(false);
            $table->json('dealbreakers')->nullable();
            $table->json('ai_consent')->nullable();
        });

        Schema::table('educations', function (Blueprint $table): void {
            $table->string('country', 80)->nullable();
            $table->string('graduation_status', 40)->nullable();
            $table->string('grade', 60)->nullable();
            $table->json('relevant_coursework')->nullable();
            $table->text('notes')->nullable();
        });

        Schema::table('experiences', function (Blueprint $table): void {
            $table->string('employment_type', 40)->nullable();
            $table->string('work_mode', 40)->nullable();
            $table->json('achievements')->nullable();
            $table->json('technologies')->nullable();
        });

        Schema::create('certifications', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('name');
            $table->string('issuer')->nullable();
            $table->date('issue_date')->nullable();
            $table->date('expiry_date')->nullable();
            $table->string('credential_id', 120)->nullable();
            $table->string('credential_url', 500)->nullable();
            $table->timestamps();
            $table->index(['user_id', 'name']);
        });

        Schema::create('projects', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('title');
            $table->text('description')->nullable();
            $table->string('role', 120)->nullable();
            $table->json('tech_stack')->nullable();
            $table->string('repository_url', 500)->nullable();
            $table->string('live_url', 500)->nullable();
            $table->timestamps();
            $table->index(['user_id', 'title']);
        });

        Schema::create('languages', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('name', 80);
            $table->string('proficiency', 40);
            $table->timestamps();
            $table->unique(['user_id', 'name']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('languages');
        Schema::dropIfExists('projects');
        Schema::dropIfExists('certifications');
        Schema::table('experiences', function (Blueprint $table): void {
            $table->dropColumn(['employment_type', 'work_mode', 'achievements', 'technologies']);
        });
        Schema::table('educations', function (Blueprint $table): void {
            $table->dropColumn(['country', 'graduation_status', 'grade', 'relevant_coursework', 'notes']);
        });
        Schema::table('profiles', function (Blueprint $table): void {
            $table->dropColumn(['headline', 'preferred_locations', 'linkedin_url', 'portfolio_url',
                'website_url', 'work_authorization', 'relocation_willing', 'dealbreakers', 'ai_consent']);
        });
    }
};
