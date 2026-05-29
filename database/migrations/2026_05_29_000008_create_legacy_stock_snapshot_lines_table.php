<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('legacy_stock_snapshot_lines', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('legacy_stock_snapshot_id')->constrained('legacy_stock_snapshots')->cascadeOnDelete();
            $table->foreignId('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->string('legacy_sku_code');
            $table->string('legacy_location_code');
            $table->foreignId('sku_id')->nullable()->constrained('skus')->nullOnDelete();
            $table->foreignId('location_id')->nullable()->constrained('locations')->nullOnDelete();
            $table->integer('quantity');
            $table->string('status');
            $table->string('error_code')->nullable();
            $table->text('error_message')->nullable();
            $table->json('metadata')->nullable();
            $table->timestamps();

            $table->index('legacy_stock_snapshot_id');
            $table->index(['tenant_id', 'legacy_sku_code', 'legacy_location_code']);
            $table->index(['tenant_id', 'sku_id', 'location_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('legacy_stock_snapshot_lines');
    }
};
