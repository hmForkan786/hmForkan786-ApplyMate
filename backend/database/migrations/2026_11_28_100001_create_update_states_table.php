<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('update_states', function (Blueprint $table) {
            $table->id();
            $table->string('state')->default('IDLE');
            $table->string('from_version')->nullable();
            $table->string('to_version')->nullable();
            $table->string('package_path')->nullable();
            $table->string('package_sha256')->nullable();
            $table->json('metadata')->nullable();
            $table->text('error_message')->nullable();
            $table->timestamp('started_at')->nullable();
            $table->timestamp('completed_at')->nullable();
            $table->timestamps();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('update_states');
    }
};
