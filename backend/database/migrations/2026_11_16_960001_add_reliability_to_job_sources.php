<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('job_sources', function (Blueprint $table) {
            if (! Schema::hasColumn('job_sources', 'consecutive_failures')) {
                $table->unsignedInteger('consecutive_failures')->default(0)->after('error_summary');
            }
            if (! Schema::hasColumn('job_sources', 'health_status')) {
                $table->string('health_status', 20)->default('unknown')->after('consecutive_failures');
            }
        });
    }

    public function down(): void
    {
        Schema::table('job_sources', function (Blueprint $table) {
            $table->dropColumn(['consecutive_failures', 'health_status']);
        });
    }
};
