<?php

return [
    'api_key' => env('INVENTORY_API_KEY'),

    'default_tenant_code' => env('INVENTORY_DEFAULT_TENANT', 'tes'),

    'pagination' => [
        'default_per_page' => (int) env('INVENTORY_DEFAULT_PER_PAGE', 50),
        'max_per_page' => (int) env('INVENTORY_MAX_PER_PAGE', 200),
    ],

    'features' => [
        'legacy_parity' => env('INVENTORY_FEATURE_LEGACY_PARITY', true),
        'replay_verification' => env('INVENTORY_FEATURE_REPLAY_VERIFICATION', true),
    ],
];
