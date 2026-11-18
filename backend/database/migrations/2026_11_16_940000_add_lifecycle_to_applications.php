<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::table('applications', function (Blueprint $table) {
            if (! Schema::hasColumn('applications', 'follow_up_date')) {
                $table->date('follow_up_date')->nullable()->after('applied_date');
            }
            if (! Schema::hasColumn('applications', 'reminder_at')) {
                $table->timestamp('reminder_at')->nullable()->after('follow_up_date');
            }
            if (! Schema::hasColumn('applications', 'interview_notes')) {
                $table->text('interview_notes')->nullable()->after('reminder_at');
            }
        });
    }

    public function down(): void
    {
        Schema::table('applications', function (Blueprint $table) {
            $table->dropColumn(['follow_up_date', 'reminder_at', 'interview_notes']);
        });
    }
};
