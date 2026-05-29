<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('inventory_balances', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->foreignId('sku_id')->constrained('skus')->restrictOnDelete();
            $table->foreignId('location_id')->constrained('locations')->restrictOnDelete();
            $table->integer('on_hand')->default(0);
            $table->integer('reserved')->default(0);
            $table->integer('committed')->default(0);
            $table->integer('damaged')->default(0);
            $table->integer('lost')->default(0);
            $table->integer('safety_stock')->default(0);
            $table->foreignId('last_ledger_entry_id')->nullable()->constrained('stock_ledger_entries')->nullOnDelete();
            $table->timestamps();

            $table->unique(['tenant_id', 'sku_id', 'location_id']);
            $table->index(['tenant_id', 'sku_id']);
            $table->index(['tenant_id', 'location_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('inventory_balances');
    }
};
