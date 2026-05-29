<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\MovementType;
use App\Models\Inventory\InventoryActor;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\StockLedgerEntry;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<StockLedgerEntry> */
class StockLedgerEntryFactory extends Factory
{
    protected $model = StockLedgerEntry::class;

    public function definition(): array
    {
        $quantity = fake()->numberBetween(1, 50);

        return [
            'tenant_id' => Tenant::factory(),
            'sku_id' => Sku::factory(),
            'location_id' => Location::factory(),
            'actor_id' => InventoryActor::factory(),
            'movement_type' => MovementType::Receipt,
            'quantity_delta' => $quantity,
            'resulting_on_hand' => $quantity,
            'source_type' => 'factory',
            'source_id' => fake()->uuid(),
            'reason_code' => null,
            'idempotency_key' => fake()->unique()->uuid(),
            'payload_hash' => hash('sha256', fake()->uuid()),
            'correlation_id' => fake()->uuid(),
            'occurred_at' => now(),
            'metadata' => [],
        ];
    }
}
