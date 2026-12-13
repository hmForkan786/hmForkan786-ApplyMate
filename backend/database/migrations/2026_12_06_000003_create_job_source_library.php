<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('job_sources', function (Blueprint $table): void {
            if (! Schema::hasColumn('job_sources', 'user_id')) {
                $table->foreignId('user_id')->nullable()->after('id')->constrained()->cascadeOnDelete();
            }
            foreach ([
                'canonical_url' => fn () => $table->string('canonical_url', 500)->nullable()->after('base_url'),
                'source_category' => fn () => $table->string('source_category', 80)->nullable(),
                'country_or_region' => fn () => $table->string('country_or_region', 20)->nullable(),
                'job_categories' => fn () => $table->json('job_categories')->nullable(),
                'job_types' => fn () => $table->json('job_types')->nullable(),
                'work_mode_coverage' => fn () => $table->json('work_mode_coverage')->nullable(),
                'description' => fn () => $table->text('description')->nullable(),
                'discovery_method' => fn () => $table->string('discovery_method', 30)->nullable(),
                'verification_status' => fn () => $table->string('verification_status', 30)->default('UNVERIFIED'),
                'integration_method' => fn () => $table->string('integration_method', 30)->default('NONE'),
                'lifecycle_status' => fn () => $table->string('lifecycle_status', 40)->default('PENDING_REVIEW'),
                'last_successful_sync_at' => fn () => $table->timestamp('last_successful_sync_at')->nullable(),
                'last_attempted_sync_at' => fn () => $table->timestamp('last_attempted_sync_at')->nullable(),
                'next_scheduled_sync_at' => fn () => $table->timestamp('next_scheduled_sync_at')->nullable(),
                'discovered_jobs_count' => fn () => $table->unsignedInteger('discovered_jobs_count')->default(0),
                'active_jobs_count' => fn () => $table->unsignedInteger('active_jobs_count')->default(0),
                'health_score' => fn () => $table->unsignedTinyInteger('health_score')->default(0),
                'user_notes' => fn () => $table->text('user_notes')->nullable(),
                'priority' => fn () => $table->unsignedInteger('priority')->default(0),
            ] as $column => $definition) {
                if (! Schema::hasColumn('job_sources', $column)) {
                    $definition();
                }
            }
        });

        Schema::table('job_sources', function (Blueprint $table): void {
            $existingIndexes = array_column(Schema::getIndexes('job_sources'), 'name');
            foreach (['lifecycle_status', 'canonical_url'] as $indexColumn) {
                $indexName = 'job_sources_user_id_' . $indexColumn . '_index';
                if (Schema::hasColumn('job_sources', 'user_id')
                    && Schema::hasColumn('job_sources', $indexColumn)
                    && ! in_array($indexName, $existingIndexes, true)) {
                    $table->index(['user_id', $indexColumn], $indexName);
                }
            }
        });

        Schema::create('source_import_rows', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_import_id')->constrained()->cascadeOnDelete();
            $table->unsignedInteger('row_number');
            $table->string('status', 20);
            $table->string('reason', 255)->nullable();
            $table->json('raw')->nullable();
            $table->json('normalized')->nullable();
            $table->timestamps();
            $table->index(['job_import_id', 'status']);
        });

        Schema::create('source_discovery_results', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->string('website_name', 255);
            $table->string('url', 500);
            $table->text('description')->nullable();
            $table->string('source_category', 80)->nullable();
            $table->string('country_region', 40)->nullable();
            $table->text('search_query');
            $table->timestamp('discovered_at');
            $table->json('evidence_urls');
            $table->string('verification_status', 30)->default('UNVERIFIED');
            $table->unsignedTinyInteger('confidence_score')->default(0);
            $table->text('confidence_basis')->nullable();
            $table->string('decision', 20)->default('PENDING');
            $table->timestamps();
            $table->index(['user_id', 'decision']);
        });

        Schema::create('source_integrations', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_source_id')->constrained()->cascadeOnDelete();
            $table->string('integration_method', 30);
            $table->json('config');
            $table->json('encrypted_credentials')->nullable();
            $table->string('status', 30)->default('DRAFT');
            $table->timestamps();
            $table->index(['user_id', 'job_source_id']);
        });

        Schema::create('source_adapter_versions', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('source_integration_id')->nullable()->constrained()->nullOnDelete();
            $table->unsignedInteger('version');
            $table->json('spec');
            $table->boolean('approved')->default(false);
            $table->boolean('enabled')->default(true);
            $table->json('fixture_result')->nullable();
            $table->timestamps();
            $table->unique(['source_integration_id', 'version']);
        });

        Schema::create('source_sync_runs', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_source_id')->constrained()->cascadeOnDelete();
            $table->string('status', 30);
            $table->unsignedInteger('items_fetched')->default(0);
            $table->unsignedInteger('items_created')->default(0);
            $table->unsignedInteger('items_deduped')->default(0);
            $table->unsignedInteger('duration_ms')->default(0);
            $table->text('error_summary')->nullable();
            $table->timestamps();
            $table->index(['job_source_id', 'created_at']);
        });

        Schema::create('source_health_checks', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_source_id')->constrained()->cascadeOnDelete();
            $table->unsignedInteger('http_status')->nullable();
            $table->string('final_url', 500)->nullable();
            $table->unsignedInteger('latency_ms')->default(0);
            $table->unsignedInteger('sample_count')->default(0);
            $table->boolean('normalization_ok')->default(false);
            $table->unsignedInteger('duplicate_count')->default(0);
            $table->text('error')->nullable();
            $table->timestamps();
            $table->index(['job_source_id', 'created_at']);
        });

        Schema::create('job_source_provenances', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('user_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_listing_id')->constrained()->cascadeOnDelete();
            $table->foreignId('job_source_id')->nullable()->constrained()->nullOnDelete();
            $table->string('original_source_url', 500)->nullable();
            $table->string('original_job_url', 500)->nullable();
            $table->string('source_job_external_id', 120)->nullable();
            $table->timestamp('discovered_at')->nullable();
            $table->timestamp('last_checked_at')->nullable();
            $table->string('extraction_method', 40)->nullable();
            $table->string('adapter_version', 40)->nullable();
            $table->string('evidence_reference', 64)->nullable();
            $table->string('extraction_status', 30)->default('UNKNOWN');
            $table->timestamps();
            $table->index(['job_listing_id', 'job_source_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('job_source_provenances');
        Schema::dropIfExists('source_health_checks');
        Schema::dropIfExists('source_sync_runs');
        Schema::dropIfExists('source_adapter_versions');
        Schema::dropIfExists('source_integrations');
        Schema::dropIfExists('source_discovery_results');
        Schema::dropIfExists('source_import_rows');
        Schema::table('job_sources', function (Blueprint $table): void {
            $table->dropForeign(['user_id']);
            $table->dropIndex(['user_id', 'lifecycle_status']);
            $table->dropIndex(['user_id', 'canonical_url']);
            $table->dropColumn(['user_id', 'canonical_url', 'source_category', 'country_or_region',
                'job_categories', 'job_types', 'work_mode_coverage', 'description', 'discovery_method',
                'verification_status', 'integration_method', 'lifecycle_status', 'last_successful_sync_at',
                'last_attempted_sync_at', 'next_scheduled_sync_at', 'discovered_jobs_count',
                'active_jobs_count', 'health_status', 'health_score', 'user_notes', 'priority']);
        });
    }
};
