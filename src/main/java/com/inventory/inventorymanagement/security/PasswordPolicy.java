package com.inventory.inventorymanagement.security;

import java.nio.charset.StandardCharsets;

public final class PasswordPolicy {
    public static final int MAX_BCRYPT_BYTES = 72;

    private PasswordPolicy() {
    }

    public static void validateBcryptLength(String password) {
        if (password != null && password.getBytes(StandardCharsets.UTF_8).length > MAX_BCRYPT_BYTES) {
            throw new IllegalArgumentException("Password must not exceed 72 UTF-8 bytes");
        }
    }
}
