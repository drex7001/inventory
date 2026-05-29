<?php

namespace App\Exceptions\Inventory;

class IdempotencyConflictException extends InventoryDomainException
{
    public function __construct(array $details = [])
    {
        parent::__construct(
            'inventory.idempotency_conflict',
            'Idempotency key was reused with a different payload.',
            409,
            $details,
        );
    }
}
