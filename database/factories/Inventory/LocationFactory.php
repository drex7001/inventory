<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\LocationType;
use App\Models\Inventory\Location;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<Location> */
class LocationFactory extends Factory
{
    protected $model = Location::class;

    public function definition(): array
    {
        return [
            'tenant_id' => Tenant::factory(),
            'location_code' => fake()->unique()->bothify('WH-?'),
            'name' => fake()->city().' Warehouse',
            'type' => LocationType::Warehouse,
            'active' => true,
            'metadata' => [],
        ];
    }
}
