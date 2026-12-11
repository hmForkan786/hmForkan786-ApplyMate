<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * Soft deletes for job listings and applications.
 *
 * Additive and safe for existing data: adds nullable deleted_at columns
 * only. Existing rows are untouched (deleted_at IS NULL = active), and
 * down() drops the columns again. Existing migrations are not modified.
 *
 * Constraint notes:
 * - job_listings has no unique constraint on its dedup/url hashes, so a
 *   soft-deleted listing never blocks creating or re-importing a listing.
 * - applications keeps unique(user_id, job_listing_id). A soft-deleted
 *   application still occupies that key, so ApplicationController@store
 *   explicitly looks up trashed rows and restores them on re-apply
 *   instead of violating the constraint.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::table('job_listings', function (Blueprint $table): void {
            $table->softDeletes();
        });

        Schema::table('applications', function (Blueprint $table): void {
            $table->softDeletes();
        });
    }

    public function down(): void
    {
        Schema::table('job_listings', function (Blueprint $table): void {
            $table->dropSoftDeletes();
        });

        Schema::table('applications', function (Blueprint $table): void {
            $table->dropSoftDeletes();
        });
    }
};
