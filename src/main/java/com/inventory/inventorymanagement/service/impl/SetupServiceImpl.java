package com.inventory.inventorymanagement.service.impl;

import com.inventory.inventorymanagement.dto.AuthResponse;
import com.inventory.inventorymanagement.dto.InitialAdminSetupRequest;
import com.inventory.inventorymanagement.dto.SetupStatusResponse;
import com.inventory.inventorymanagement.dto.UserResponse;
import com.inventory.inventorymanagement.entity.AppUser;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.entity.UserStatus;
import com.inventory.inventorymanagement.exception.DuplicateResourceException;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.security.JwtTokenService;
import com.inventory.inventorymanagement.security.PasswordPolicy;
import com.inventory.inventorymanagement.service.SetupService;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.http.HttpStatus;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;
import org.springframework.web.server.ResponseStatusException;

import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Locale;

@Service
public class SetupServiceImpl implements SetupService {

    private final UserRepository userRepository;
    private final PasswordEncoder passwordEncoder;
    private final JwtTokenService tokenService;
    private final String configuredSetupToken;

    public SetupServiceImpl(
            UserRepository userRepository,
            PasswordEncoder passwordEncoder,
            JwtTokenService tokenService,
            @Value("${app.setup.token:}") String configuredSetupToken) {
        this.userRepository = userRepository;
        this.passwordEncoder = passwordEncoder;
        this.tokenService = tokenService;
        this.configuredSetupToken = configuredSetupToken == null ? "" : configuredSetupToken.trim();
    }

    @Override
    @Transactional(readOnly = true)
    public SetupStatusResponse getStatus() {
        boolean initialized = userRepository.count() > 0;
        boolean setupAvailable = !initialized && !configuredSetupToken.isBlank();
        return new SetupStatusResponse(initialized, setupAvailable);
    }

    @Override
    @Transactional
    public synchronized AuthResponse createInitialAdmin(String providedToken, InitialAdminSetupRequest request) {
        if (configuredSetupToken.isBlank() || providedToken == null
                || !MessageDigest.isEqual(
                        configuredSetupToken.getBytes(StandardCharsets.UTF_8),
                        providedToken.trim().getBytes(StandardCharsets.UTF_8))) {
            throw new ResponseStatusException(HttpStatus.FORBIDDEN, "Invalid or missing setup token");
        }

        if (userRepository.count() > 0) {
            throw new DuplicateResourceException("Initial administrator setup has already been completed");
        }

        PasswordPolicy.validateBcryptLength(request.password());

        String normalizedEmail = request.email().trim().toLowerCase(Locale.ROOT);
        AppUser admin = new AppUser(
                request.name().trim(),
                normalizedEmail,
                passwordEncoder.encode(request.password()),
                UserRole.ADMIN,
                UserStatus.ACTIVE
        );

        try {
            AppUser saved = userRepository.saveAndFlush(admin);
            return new AuthResponse(tokenService.generate(saved), UserResponse.from(saved));
        } catch (DataIntegrityViolationException ex) {
            throw new DuplicateResourceException("An account with this email already exists");
        }
    }
}
