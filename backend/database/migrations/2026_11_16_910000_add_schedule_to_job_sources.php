<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('job_sources', function (Blueprint $table) {
            if (! Schema::hasColumn('job_sources', 'schedule_enabled')) {
                $table->boolean('schedule_enabled')->default(false)->after('enabled');
            }
            if (! Schema::hasColumn('job_sources', 'schedule_interval_minutes')) {
                $table->unsignedInteger('schedule_interval_minutes')->default(60)->after('schedule_enabled');
            }
            if (! Schema::hasColumn('job_sources', 'next_run_at')) {
                $table->timestamp('next_run_at')->nullable()->after('schedule_interval_minutes');
            }
        });
    }

    public function down(): void
    {
        Schema::table('job_sources', function (Blueprint $table) {
            $table->dropColumn(['schedule_enabled', 'schedule_interval_minutes', 'next_run_at']);
        });
    }
};
