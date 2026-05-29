<?php

namespace Database\Factories\Inventory;

use App\Enums\Inventory\ActorType;
use App\Models\Inventory\InventoryActor;
use App\Models\Inventory\Tenant;
use Illuminate\Database\Eloquent\Factories\Factory;

/** @extends Factory<InventoryActor> */
class InventoryActorFactory extends Factory
{
    protected $model = InventoryActor::class;

    public function definition(): array
    {
        $type = fake()->randomElement(ActorType::cases());

        return [
            'tenant_id' => Tenant::factory(),
            'user_id' => null,
            'type' => $type,
            'external_ref' => $type->value.':'.fake()->unique()->numberBetween(1000, 9999),
            'name' => fake()->name(),
            'active' => true,
        ];
    }
}
