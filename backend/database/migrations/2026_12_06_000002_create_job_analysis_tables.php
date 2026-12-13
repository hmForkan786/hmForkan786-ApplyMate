<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('job_listings', function (Blueprint $table): void {
            $table->string('content_hash', 64)->nullable()->after('dedup_hash');
            $table->foreignId('duplicate_of_id')->nullable()->after('content_hash')->constrained('job_listings')->nullOnDelete();
            $table->decimal('dedup_score', 5, 4)->nullable();
            $table->string('duplicate_status', 20)->default('unique');
            $table->index('content_hash');
            $table->index('duplicate_status');
        });

        Schema::create('job_analyses', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_listing_id')->constrained()->cascadeOnDelete();
            $table->string('provider', 40);
            $table->string('model', 120)->nullable();
            $table->json('analysis');
            $table->json('provenance');
            $table->timestamps();
            $table->index(['user_id', 'job_listing_id']);
        });

        Schema::create('job_profile_assessments', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_listing_id')->constrained()->cascadeOnDelete();
            $table->unsignedInteger('score');
            $table->string('recommendation', 40);
            $table->json('breakdown');
            $table->json('matched');
            $table->json('missing');
            $table->json('provenance');
            $table->timestamps();
            $table->index(['user_id', 'job_listing_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('job_profile_assessments');
        Schema::dropIfExists('job_analyses');
        Schema::table('job_listings', function (Blueprint $table): void {
            if (in_array('job_listings_duplicate_of_id_foreign', array_column(Schema::getIndexes('job_listings'), 'name'), true)
                || in_array('job_listings_duplicate_of_id_foreign', array_column(Schema::getForeignKeys('job_listings'), 'name'), true)) {
                $table->dropForeign(['duplicate_of_id']);
            }
            $table->dropColumn(['content_hash', 'duplicate_of_id', 'dedup_score', 'duplicate_status']);
        });
    }
};
