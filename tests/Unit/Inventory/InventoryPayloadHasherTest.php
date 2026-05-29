<?php

use App\Services\Inventory\InventoryPayloadHasher;
use App\Services\Inventory\SellableQuantity;

it('hashes equivalent payloads consistently regardless of object key order', function (): void {
    $hasher = new InventoryPayloadHasher;

    expect($hasher->hash([
        'sku_code' => 'SKU-001',
        'metadata' => ['b' => 2, 'a' => 1],
    ]))->toBe($hasher->hash([
        'metadata' => ['a' => 1, 'b' => 2],
        'sku_code' => 'SKU-001',
    ]));
});

it('calculates sellable quantity without returning negative values', function (): void {
    $sellable = new SellableQuantity;

    expect($sellable->calculate(onHand: 10, reserved: 2, committed: 1, damaged: 1, lost: 1, safetyStock: 2))->toBe(3)
        ->and($sellable->calculate(onHand: 3, reserved: 10))->toBe(0);
});
