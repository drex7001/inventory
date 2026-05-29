<?php

namespace Database\Factories\Inventory;

use App\Models\Inventory\InventoryBalance;
use App\Models\Inventory\Location;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<InventoryBalance> */
class InventoryBalanceFactory extends Factory
{
    protected $model = InventoryBalance::class;

    public function definition(): array
    {
        return [
            'tenant_id' => Tenant::factory(),
            'sku_id' => Sku::factory(),
            'location_id' => Location::factory(),
            'on_hand' => fake()->numberBetween(0, 100),
            'reserved' => 0,
            'committed' => 0,
            'damaged' => 0,
            'lost' => 0,
            'safety_stock' => 0,
            'last_ledger_entry_id' => null,
        ];
    }
}
