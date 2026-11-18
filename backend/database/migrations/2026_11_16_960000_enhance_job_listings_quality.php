<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('job_listings', function (Blueprint $table) {
            if (! Schema::hasColumn('job_listings', 'dedup_hash')) {
                $table->string('dedup_hash', 64)->nullable()->index()->after('url_hash');
            }
            if (! Schema::hasColumn('job_listings', 'data_quality')) {
                $table->string('data_quality', 20)->default('partial')->after('dedup_hash');
            }
            if (! Schema::hasColumn('job_listings', 'quality_issues')) {
                $table->json('quality_issues')->nullable()->after('data_quality');
            }
            if (! Schema::hasColumn('job_listings', 'sponsorship_evidence')) {
                $table->string('sponsorship_evidence')->nullable()->after('sponsorship_status');
            }
            if (! Schema::hasColumn('job_listings', 'expires_at')) {
                $table->date('expires_at')->nullable()->after('application_deadline');
            }
        });
    }

    public function down(): void
    {
        Schema::table('job_listings', function (Blueprint $table) {
            $table->dropColumn(['dedup_hash', 'data_quality', 'quality_issues', 'sponsorship_evidence', 'expires_at']);
        });
    }
};
