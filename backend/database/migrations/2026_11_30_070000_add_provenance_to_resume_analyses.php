<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('resume_analyses', function (Blueprint $table): void {
            $table->string('generated_by_provider', 80)->nullable();
            $table->string('generated_by_model', 120)->nullable();
            $table->boolean('is_mock')->default(false);
            $table->index(['user_id', 'generated_by_provider']);
        });
    }

    public function down(): void
    {
        Schema::table('resume_analyses', function (Blueprint $table): void {
            $table->dropIndex(['user_id', 'generated_by_provider']);
            $table->dropColumn(['generated_by_provider', 'generated_by_model', 'is_mock']);
        });
    }
};
