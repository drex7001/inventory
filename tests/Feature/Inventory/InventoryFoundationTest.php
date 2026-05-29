<?php

use App\Models\Inventory\Tenant;

beforeEach(function (): void {
    config(['inventory.api_key' => 'test-inventory-key']);

    Tenant::factory()->create(['code' => 'tes']);
});

it('rejects missing inventory api keys', function (): void {
    $this->withHeader('X-Tenant-Code', 'tes')
        ->getJson('/api/inventory/balances')
        ->assertUnauthorized()
        ->assertJsonPath('error.code', 'inventory.unauthorized');
});

it('rejects unknown tenants', function (): void {
    $this->withHeaders([
        'X-Inventory-Api-Key' => 'test-inventory-key',
        'X-Tenant-Code' => 'missing',
    ])->getJson('/api/inventory/balances')
        ->assertNotFound()
        ->assertJsonPath('error.code', 'inventory.tenant_not_found');
});
