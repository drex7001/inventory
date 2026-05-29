<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('inventory_drift_lines', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('inventory_drift_report_id')->constrained('inventory_drift_reports')->cascadeOnDelete();
            $table->foreignId('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->foreignId('sku_id')->nullable()->constrained('skus')->nullOnDelete();
            $table->foreignId('location_id')->nullable()->constrained('locations')->nullOnDelete();
            $table->string('sku_code');
            $table->string('location_code');
            $table->integer('legacy_quantity');
            $table->integer('inventory_quantity');
            $table->integer('delta');
            $table->string('classification');
            $table->json('metadata')->nullable();
            $table->timestamps();

            $table->index('inventory_drift_report_id');
            $table->index(['tenant_id', 'sku_code', 'location_code']);
            $table->index(['tenant_id', 'classification']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('inventory_drift_lines');
    }
};
