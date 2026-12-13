<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('backup_records', function (Blueprint $table) {
            $table->id();
            $table->string('backup_id')->unique();
            $table->string('status')->default('created');
            $table->string('format_version')->default('1.0');
            $table->string('application_version')->nullable();
            $table->string('archive_path');
            $table->unsignedBigInteger('size_bytes')->default(0);
            $table->string('database_driver')->nullable();
            $table->json('manifest')->nullable();
            $table->json('included_files')->nullable();
            $table->timestamp('verified_at')->nullable();
            $table->timestamps();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('backup_records');
    }
};
