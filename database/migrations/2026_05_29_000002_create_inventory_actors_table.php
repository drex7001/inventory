<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('inventory_actors', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->foreignId('user_id')->nullable()->constrained('users')->nullOnDelete();
            $table->string('type');
            $table->string('external_ref')->nullable();
            $table->string('name');
            $table->boolean('active')->default(true);
            $table->timestamps();

            $table->index(['tenant_id', 'type']);
            $table->unique(['tenant_id', 'external_ref']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('inventory_actors');
    }
};
