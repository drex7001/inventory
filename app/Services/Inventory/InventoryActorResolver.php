<?php

namespace App\Services\Inventory;

use App\Enums\Inventory\ActorType;
use App\Models\Inventory\InventoryActor;
use App\Models\Inventory\Tenant;

class InventoryActorResolver
{
    public function resolve(Tenant $tenant, string $actorRef): InventoryActor
    {
        $type = $this->typeFromRef($actorRef);

        return InventoryActor::query()->firstOrCreate(
            ['tenant_id' => $tenant->id, 'external_ref' => $actorRef],
            [
                'type' => $type->value,
                'name' => $actorRef,
                'active' => true,
            ],
        );
    }

    private function typeFromRef(string $actorRef): ActorType
    {
        return match (strtolower(strtok($actorRef, ':') ?: 'system')) {
            'user' => ActorType::User,
            'integration' => ActorType::Integration,
            'migration' => ActorType::Migration,
            default => ActorType::System,
        };
    }
}
