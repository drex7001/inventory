<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\TrackingType;
use App\Models\Inventory\Sku;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<Sku> */
class SkuFactory extends Factory
{
    protected $model = Sku::class;

    public function definition(): array
    {
        return [
            'tenant_id' => Tenant::factory(),
            'sku_code' => fake()->unique()->bothify('SKU-###'),
            'name' => fake()->words(3, true),
            'tracking_type' => TrackingType::Quantity,
            'active' => true,
            'metadata' => [],
        ];
    }
}
