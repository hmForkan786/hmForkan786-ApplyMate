<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        if (! Schema::hasTable('job_imports')) {
            Schema::create('job_imports', function (Blueprint $table) {
                $table->id();
                $table->foreignId('job_source_id')->constrained('job_sources')->cascadeOnDelete();
                $table->string('status', 40)->default('running');
                $table->unsignedInteger('imported_count')->default(0);
                $table->unsignedInteger('updated_count')->default(0);
                $table->unsignedInteger('skipped_count')->default(0);
                $table->unsignedInteger('error_count')->default(0);
                $table->json('errors')->nullable();
                $table->unsignedInteger('duration_ms')->nullable();
                $table->timestamp('started_at')->nullable();
                $table->timestamp('finished_at')->nullable();
                $table->timestamps();
            });
        }

        Schema::table('job_sources', function (Blueprint $table) {
            if (! Schema::hasColumn('job_sources', 'website')) {
                $table->string('website')->nullable()->after('type');
            }
            if (! Schema::hasColumn('job_sources', 'enabled')) {
                $table->boolean('enabled')->default(true)->after('website');
            }
            if (! Schema::hasColumn('job_sources', 'config')) {
                $table->text('config')->nullable()->after('enabled');
            }
            if (! Schema::hasColumn('job_sources', 'last_import_status')) {
                $table->string('last_import_status', 40)->nullable()->after('config');
            }
            if (! Schema::hasColumn('job_sources', 'last_imported_at')) {
                $table->timestamp('last_imported_at')->nullable()->after('last_import_status');
            }
            if (! Schema::hasColumn('job_sources', 'error_summary')) {
                $table->text('error_summary')->nullable()->after('last_imported_at');
            }
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('job_imports');
    }
};
