<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('locations', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->string('location_code');
            $table->string('name');
            $table->string('type')->default('warehouse');
            $table->boolean('active')->default(true);
            $table->json('metadata')->nullable();
            $table->timestamps();

            $table->unique(['tenant_id', 'location_code']);
            $table->index(['tenant_id', 'type', 'active']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('locations');
    }
};
