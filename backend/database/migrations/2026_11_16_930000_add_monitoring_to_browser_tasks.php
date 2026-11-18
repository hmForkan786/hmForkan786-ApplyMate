<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('browser_tasks', function (Blueprint $table) {
            if (! Schema::hasColumn('browser_tasks', 'queued_at')) {
                $table->timestamp('queued_at')->nullable()->after('status');
            }
            if (! Schema::hasColumn('browser_tasks', 'retry_count')) {
                $table->unsignedTinyInteger('retry_count')->default(0)->after('queued_at');
            }
            if (! Schema::hasColumn('browser_tasks', 'error_category')) {
                $table->string('error_category', 40)->nullable()->after('error');
            }
            if (! Schema::hasColumn('browser_tasks', 'worker_status')) {
                $table->unsignedSmallInteger('worker_status')->nullable()->after('error_category');
            }
            if (! Schema::hasColumn('browser_tasks', 'duration_ms')) {
                $table->unsignedInteger('duration_ms')->nullable()->after('worker_status');
            }
        });
    }

    public function down(): void
    {
        Schema::table('browser_tasks', function (Blueprint $table) {
            $table->dropColumn(['queued_at', 'retry_count', 'error_category', 'worker_status', 'duration_ms']);
        });
    }
};
