<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('stock_ledger_entries', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('tenant_id')->constrained('tenants')->cascadeOnDelete();
            $table->foreignId('sku_id')->constrained('skus')->restrictOnDelete();
            $table->foreignId('location_id')->constrained('locations')->restrictOnDelete();
            $table->foreignId('actor_id')->constrained('inventory_actors')->restrictOnDelete();
            $table->string('movement_type');
            $table->integer('quantity_delta');
            $table->integer('resulting_on_hand');
            $table->string('source_type')->nullable();
            $table->string('source_id')->nullable();
            $table->string('reason_code')->nullable();
            $table->string('idempotency_key');
            $table->string('payload_hash', 64);
            $table->string('correlation_id')->nullable();
            $table->timestamp('occurred_at');
            $table->json('metadata')->nullable();
            $table->timestamps();

            $table->unique(['tenant_id', 'idempotency_key']);
            $table->index(['tenant_id', 'sku_id', 'location_id', 'occurred_at']);
            $table->index(['tenant_id', 'movement_type']);
            $table->index(['tenant_id', 'source_type', 'source_id']);
            $table->index(['tenant_id', 'correlation_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('stock_ledger_entries');
    }
};
