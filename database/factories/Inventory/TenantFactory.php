<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\TenantStatus;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<Tenant> */
class TenantFactory extends Factory
{
    protected $model = Tenant::class;

    public function definition(): array
    {
        return [
            'code' => fake()->unique()->bothify('tenant-####'),
            'name' => fake()->company(),
            'status' => TenantStatus::Active,
        ];
    }
}
