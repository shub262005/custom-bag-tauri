package com.inventory.inventorymanagement.service;

import com.inventory.inventorymanagement.dto.LoginRequest;
import com.inventory.inventorymanagement.entity.AppUser;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.entity.UserStatus;
import com.inventory.inventorymanagement.exception.InvalidCredentialsException;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.security.JwtTokenService;
import com.inventory.inventorymanagement.service.impl.AuthServiceImpl;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.extension.ExtendWith;
import org.mockito.Mock;
import org.mockito.junit.jupiter.MockitoExtension;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;

import java.util.Optional;

import static org.junit.jupiter.api.Assertions.*;
import static org.mockito.Mockito.*;

@ExtendWith(MockitoExtension.class)
class AuthServiceTest {
    @Mock UserRepository users;
    @Mock JwtTokenService tokens;
    private BCryptPasswordEncoder encoder;
    private AuthServiceImpl service;

    @BeforeEach
    void setUp() {
        encoder = new BCryptPasswordEncoder(4);
        service = new AuthServiceImpl(users, encoder, tokens);
    }

    @Test
    void loginWithCorrectCredentialsReturnsTokenAndSafeUser() {
        AppUser user = activeUser();
        when(users.findByEmail("cashier@example.com")).thenReturn(Optional.of(user));
        when(tokens.generate(user)).thenReturn("signed.jwt.token");

        var response = service.login(new LoginRequest("CASHIER@example.com", "password123"));

        assertEquals("signed.jwt.token", response.token());
        assertEquals(3L, response.user().id());
        assertEquals(UserRole.CASHIER, response.user().role());
    }

    @Test
    void loginWithWrongPasswordIsRejected() {
        when(users.findByEmail("cashier@example.com")).thenReturn(Optional.of(activeUser()));
        assertThrows(InvalidCredentialsException.class,
                () -> service.login(new LoginRequest("cashier@example.com", "wrong-pass")));
        verifyNoInteractions(tokens);
    }

    @Test
    void loginWithUnknownEmailIsRejected() {
        when(users.findByEmail("missing@example.com")).thenReturn(Optional.empty());
        assertThrows(InvalidCredentialsException.class,
                () -> service.login(new LoginRequest("missing@example.com", "password123")));
    }

    @Test
    void inactiveUserCannotLogin() {
        AppUser user = activeUser();
        user.setStatus(UserStatus.INACTIVE);
        when(users.findByEmail("cashier@example.com")).thenReturn(Optional.of(user));
        assertThrows(InvalidCredentialsException.class,
                () -> service.login(new LoginRequest("cashier@example.com", "password123")));
    }

    private AppUser activeUser() {
        AppUser user = new AppUser("Cashier", "cashier@example.com", encoder.encode("password123"),
                UserRole.CASHIER, UserStatus.ACTIVE);
        user.setId(3L);
        return user;
    }
}
