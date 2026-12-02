package com.inventory.inventorymanagement.service;

import com.inventory.inventorymanagement.dto.InitialAdminSetupRequest;
import com.inventory.inventorymanagement.entity.AppUser;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.entity.UserStatus;
import com.inventory.inventorymanagement.exception.DuplicateResourceException;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.security.JwtTokenService;
import com.inventory.inventorymanagement.service.impl.SetupServiceImpl;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.extension.ExtendWith;
import org.mockito.ArgumentCaptor;
import org.mockito.Mock;
import org.mockito.junit.jupiter.MockitoExtension;
import org.springframework.http.HttpStatus;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;
import org.springframework.web.server.ResponseStatusException;

import static org.junit.jupiter.api.Assertions.*;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.*;

@ExtendWith(MockitoExtension.class)
class SetupServiceTest {

    @Mock UserRepository users;
    @Mock JwtTokenService tokens;
    private BCryptPasswordEncoder encoder;

    @BeforeEach
    void setUp() {
        encoder = new BCryptPasswordEncoder(4);
    }

    @Test
    void statusReflectsUserCountAndTokenPresence() {
        when(users.count()).thenReturn(0L);
        var disabled = new SetupServiceImpl(users, encoder, tokens, "").getStatus();
        assertFalse(disabled.initialized());
        assertFalse(disabled.setupAvailable());

        var enabled = new SetupServiceImpl(users, encoder, tokens, "secret-token").getStatus();
        assertFalse(enabled.initialized());
        assertTrue(enabled.setupAvailable());

        when(users.count()).thenReturn(1L);
        var initialized = new SetupServiceImpl(users, encoder, tokens, "secret-token").getStatus();
        assertTrue(initialized.initialized());
        assertFalse(initialized.setupAvailable());
    }

    @Test
    void createInitialAdminRejectsMissingOrWrongOrBlankConfiguredToken() {
        var serviceNoToken = new SetupServiceImpl(users, encoder, tokens, "");
        var req = new InitialAdminSetupRequest("Owner", "owner@roopam.local", "Password!2026");

        ResponseStatusException noConfigured = assertThrows(ResponseStatusException.class,
                () -> serviceNoToken.createInitialAdmin("anything", req));
        assertEquals(HttpStatus.FORBIDDEN, noConfigured.getStatusCode());

        var service = new SetupServiceImpl(users, encoder, tokens, "valid-setup-token");
        ResponseStatusException wrong = assertThrows(ResponseStatusException.class,
                () -> service.createInitialAdmin("wrong-token", req));
        assertEquals(HttpStatus.FORBIDDEN, wrong.getStatusCode());

        ResponseStatusException missing = assertThrows(ResponseStatusException.class,
                () -> service.createInitialAdmin(null, req));
        assertEquals(HttpStatus.FORBIDDEN, missing.getStatusCode());
        verifyNoInteractions(users);
    }

    @Test
    void createInitialAdminRejectsWhenUsersAlreadyExist() {
        when(users.count()).thenReturn(1L);
        var service = new SetupServiceImpl(users, encoder, tokens, "valid-setup-token");
        var req = new InitialAdminSetupRequest("Owner", "owner@roopam.local", "Password!2026");

        assertThrows(DuplicateResourceException.class,
                () -> service.createInitialAdmin("valid-setup-token", req));
        verify(users, never()).saveAndFlush(any());
    }

    @Test
    void createInitialAdminHashesPasswordCreatesAdminAndReturnsToken() {
        when(users.count()).thenReturn(0L);
        when(users.saveAndFlush(any(AppUser.class))).thenAnswer(invocation -> {
            AppUser saved = invocation.getArgument(0);
            saved.setId(1L);
            return saved;
        });
        when(tokens.generate(any(AppUser.class))).thenReturn("admin.jwt");

        var service = new SetupServiceImpl(users, encoder, tokens, "valid-setup-token");
        var response = service.createInitialAdmin("valid-setup-token",
                new InitialAdminSetupRequest(" Store Owner ", " Owner@Roopam.Local ", "Password!2026"));

        ArgumentCaptor<AppUser> captor = ArgumentCaptor.forClass(AppUser.class);
        verify(users).saveAndFlush(captor.capture());
        AppUser saved = captor.getValue();
        assertEquals("Store Owner", saved.getName());
        assertEquals("owner@roopam.local", saved.getEmail());
        assertEquals(UserRole.ADMIN, saved.getRole());
        assertEquals(UserStatus.ACTIVE, saved.getStatus());
        assertTrue(encoder.matches("Password!2026", saved.getPasswordHash()));
        assertEquals("admin.jwt", response.token());
        assertEquals(UserRole.ADMIN, response.user().role());
    }
}
