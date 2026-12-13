<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('notifications', function (Blueprint $table): void {
            if (! Schema::hasColumn('notifications', 'job_listing_id')) {
                $table->foreignId('job_listing_id')->nullable()->after('application_id')
                    ->constrained('job_listings')->nullOnDelete();
            }
        });
    }

    public function down(): void
    {
        Schema::table('notifications', function (Blueprint $table): void {
            if (Schema::hasColumn('notifications', 'job_listing_id')) {
                $table->dropForeign(['job_listing_id']);
                $table->dropColumn('job_listing_id');
            }
        });
    }
};
