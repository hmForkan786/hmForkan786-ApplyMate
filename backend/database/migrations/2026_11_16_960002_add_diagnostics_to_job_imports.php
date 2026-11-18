<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    /**
     * Extend the existing import history with diagnostics that were previously
     * only derivable by re-reading the raw error list. No new history table is
     * introduced so existing import records remain valid.
     */
    public function up(): void
    {
        Schema::table('job_imports', function (Blueprint $table) {
            if (! Schema::hasColumn('job_imports', 'duplicate_count')) {
                $table->unsignedInteger('duplicate_count')->default(0)->after('updated_count');
            }
            if (! Schema::hasColumn('job_imports', 'validation_failed_count')) {
                $table->unsignedInteger('validation_failed_count')->default(0)->after('skipped_count');
            }
            if (! Schema::hasColumn('job_imports', 'error_categories')) {
                $table->json('error_categories')->nullable()->after('errors');
            }
        });

        Schema::table('job_sources', function (Blueprint $table) {
            if (! Schema::hasColumn('job_sources', 'last_success_at')) {
                $table->timestamp('last_success_at')->nullable()->after('last_imported_at');
            }
        });
    }

    public function down(): void
    {
        Schema::table('job_imports', function (Blueprint $table) {
            $table->dropColumn(['duplicate_count', 'validation_failed_count', 'error_categories']);
        });

        Schema::table('job_sources', function (Blueprint $table) {
            $table->dropColumn('last_success_at');
        });
    }
};
