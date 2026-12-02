package com.inventory.inventorymanagement.service;

import com.inventory.inventorymanagement.dto.AuthResponse;
import com.inventory.inventorymanagement.dto.LoginRequest;

public interface AuthService {
    AuthResponse login(LoginRequest request);
}
