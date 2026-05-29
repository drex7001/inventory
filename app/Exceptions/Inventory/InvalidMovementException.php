<?php

namespace App\Exceptions\Inventory;

class InvalidMovementException extends InventoryDomainException
{
    public function __construct(string $message, array $details = [])
    {
        parent::__construct('inventory.invalid_movement', $message, 422, $details);
    }
}
