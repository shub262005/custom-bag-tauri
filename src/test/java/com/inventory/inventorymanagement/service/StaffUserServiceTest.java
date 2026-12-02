package com.inventory.inventorymanagement.service;

import com.inventory.inventorymanagement.dto.CreateStaffUserRequest;
import com.inventory.inventorymanagement.dto.ResetStaffPasswordRequest;
import com.inventory.inventorymanagement.dto.UpdateStaffRoleRequest;
import com.inventory.inventorymanagement.dto.UpdateStaffStatusRequest;
import com.inventory.inventorymanagement.entity.AppUser;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.entity.UserStatus;
import com.inventory.inventorymanagement.exception.DuplicateResourceException;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.security.CurrentUserService;
import com.inventory.inventorymanagement.service.impl.StaffUserServiceImpl;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.extension.ExtendWith;
import org.mockito.Mock;
import org.mockito.junit.jupiter.MockitoExtension;
import org.springframework.security.crypto.bcrypt.BCryptPasswordEncoder;

import java.util.Optional;

import static org.junit.jupiter.api.Assertions.*;
import static org.mockito.ArgumentMatchers.any;
import static org.mockito.Mockito.*;

@ExtendWith(MockitoExtension.class)
class StaffUserServiceTest {

    @Mock UserRepository userRepository;
    @Mock CurrentUserService currentUserService;
    private BCryptPasswordEncoder encoder;
    private StaffUserServiceImpl service;

    @BeforeEach
    void setUp() {
        encoder = new BCryptPasswordEncoder(4);
        service = new StaffUserServiceImpl(userRepository, encoder, currentUserService);
    }

    @Test
    void createUserHashesPasswordAndNormalizesEmail() {
        when(userRepository.existsByEmail("cashier@roopam.local")).thenReturn(false);
        when(userRepository.saveAndFlush(any(AppUser.class))).thenAnswer(inv -> {
            AppUser u = inv.getArgument(0);
            u.setId(5L);
            return u;
        });

        var result = service.createUser(new CreateStaffUserRequest(
                " Cashier ", " CASHIER@Roopam.Local ", "SecretPass!1", UserRole.CASHIER));

        assertEquals(5L, result.id());
        assertEquals("cashier@roopam.local", result.email());
        assertEquals(UserRole.CASHIER, result.role());
        assertEquals(UserStatus.ACTIVE, result.status());
    }

    @Test
    void createUserRejectsDuplicateEmail() {
        when(userRepository.existsByEmail("cashier@roopam.local")).thenReturn(true);
        assertThrows(DuplicateResourceException.class, () -> service.createUser(
                new CreateStaffUserRequest("Cashier", "cashier@roopam.local", "SecretPass!1", UserRole.CASHIER)));
    }

    @Test
    void preventsDeactivatingSelfOrLastActiveAdmin() {
        AppUser admin = new AppUser("Admin", "admin@roopam.local", "hash", UserRole.ADMIN, UserStatus.ACTIVE);
        admin.setId(1L);
        when(userRepository.findById(1L)).thenReturn(Optional.of(admin));
        when(currentUserService.getCurrentUser()).thenReturn(
                Optional.of(new CurrentUserService.CurrentUser(1L, "admin@roopam.local", UserRole.ADMIN)));

        assertThrows(IllegalArgumentException.class,
                () -> service.updateStatus(1L, new UpdateStaffStatusRequest(UserStatus.INACTIVE)));

        when(currentUserService.getCurrentUser()).thenReturn(
                Optional.of(new CurrentUserService.CurrentUser(99L, "other@roopam.local", UserRole.ADMIN)));
        when(userRepository.countByRoleAndStatus(UserRole.ADMIN, UserStatus.ACTIVE)).thenReturn(1L);

        assertThrows(IllegalArgumentException.class,
                () -> service.updateStatus(1L, new UpdateStaffStatusRequest(UserStatus.INACTIVE)));

        assertThrows(IllegalArgumentException.class,
                () -> service.updateRole(1L, new UpdateStaffRoleRequest(UserRole.CASHIER)));
    }

    @Test
    void allowsDeactivatingOneAdminWhenAnotherActiveAdminExists() {
        AppUser admin2 = new AppUser("Admin 2", "admin2@roopam.local", "hash", UserRole.ADMIN, UserStatus.ACTIVE);
        admin2.setId(2L);
        when(userRepository.findById(2L)).thenReturn(Optional.of(admin2));
        when(currentUserService.getCurrentUser()).thenReturn(
                Optional.of(new CurrentUserService.CurrentUser(1L, "admin1@roopam.local", UserRole.ADMIN)));
        when(userRepository.countByRoleAndStatus(UserRole.ADMIN, UserStatus.ACTIVE)).thenReturn(2L);
        when(userRepository.saveAndFlush(any(AppUser.class))).thenAnswer(inv -> inv.getArgument(0));

        var result = service.updateStatus(2L, new UpdateStaffStatusRequest(UserStatus.INACTIVE));
        assertEquals(UserStatus.INACTIVE, result.status());
    }

    @Test
    void resetPasswordEncodesNewBcryptHash() {
        AppUser cashier = new AppUser("Cashier", "cashier@roopam.local", "oldHash", UserRole.CASHIER, UserStatus.ACTIVE);
        cashier.setId(3L);
        when(userRepository.findById(3L)).thenReturn(Optional.of(cashier));
        when(userRepository.saveAndFlush(any(AppUser.class))).thenAnswer(inv -> inv.getArgument(0));

        service.resetPassword(3L, new ResetStaffPasswordRequest("NewPassword!2026"));

        assertTrue(encoder.matches("NewPassword!2026", cashier.getPasswordHash()));
    }
}
