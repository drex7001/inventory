<?php

namespace App\Exceptions\Inventory;

class MissingIdempotencyKeyException extends InventoryDomainException
{
    public function __construct()
    {
        parent::__construct(
            'inventory.idempotency_key_required',
            'Idempotency-Key header is required for stock writes.',
            422,
        );
    }
}
