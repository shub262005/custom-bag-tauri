package com.inventory.inventorymanagement.service.impl;

import com.inventory.inventorymanagement.dto.*;
import com.inventory.inventorymanagement.entity.AppUser;
import com.inventory.inventorymanagement.entity.UserRole;
import com.inventory.inventorymanagement.entity.UserStatus;
import com.inventory.inventorymanagement.exception.DuplicateResourceException;
import com.inventory.inventorymanagement.exception.ResourceNotFoundException;
import com.inventory.inventorymanagement.repository.UserRepository;
import com.inventory.inventorymanagement.security.CurrentUserService;
import com.inventory.inventorymanagement.security.PasswordPolicy;
import com.inventory.inventorymanagement.service.StaffUserService;
import org.springframework.dao.DataIntegrityViolationException;
import org.springframework.security.crypto.password.PasswordEncoder;
import org.springframework.stereotype.Service;
import org.springframework.transaction.annotation.Transactional;

import java.util.List;
import java.util.Locale;

@Service
public class StaffUserServiceImpl implements StaffUserService {

    private final UserRepository userRepository;
    private final PasswordEncoder passwordEncoder;
    private final CurrentUserService currentUserService;

    public StaffUserServiceImpl(
            UserRepository userRepository,
            PasswordEncoder passwordEncoder,
            CurrentUserService currentUserService) {
        this.userRepository = userRepository;
        this.passwordEncoder = passwordEncoder;
        this.currentUserService = currentUserService;
    }

    @Override
    @Transactional(readOnly = true)
    public List<StaffUserResponse> listUsers() {
        return userRepository.findAllByOrderByCreatedAtAscIdAsc().stream()
                .map(StaffUserResponse::from)
                .toList();
    }

    @Override
    @Transactional
    public StaffUserResponse createUser(CreateStaffUserRequest request) {
        String normalizedEmail = normalizeEmail(request.email());
        if (userRepository.existsByEmail(normalizedEmail)) {
            throw new DuplicateResourceException("An account with this email already exists");
        }
        PasswordPolicy.validateBcryptLength(request.password());

        AppUser user = new AppUser(
                request.name().trim(),
                normalizedEmail,
                passwordEncoder.encode(request.password()),
                request.role(),
                UserStatus.ACTIVE
        );
        try {
            return StaffUserResponse.from(userRepository.saveAndFlush(user));
        } catch (DataIntegrityViolationException ex) {
            throw new DuplicateResourceException("An account with this email already exists");
        }
    }

    @Override
    @Transactional
    public StaffUserResponse updateRole(Long id, UpdateStaffRoleRequest request) {
        AppUser user = findUser(id);
        if (user.getStatus() == UserStatus.ACTIVE
                && user.getRole() == UserRole.ADMIN
                && request.role() != UserRole.ADMIN
                && userRepository.countByRoleAndStatus(UserRole.ADMIN, UserStatus.ACTIVE) <= 1) {
            throw new IllegalArgumentException("Cannot change role of the last active administrator");
        }
        user.setRole(request.role());
        return StaffUserResponse.from(userRepository.saveAndFlush(user));
    }

    @Override
    @Transactional
    public StaffUserResponse updateStatus(Long id, UpdateStaffStatusRequest request) {
        AppUser user = findUser(id);
        if (request.status() == UserStatus.INACTIVE) {
            boolean isSelf = currentUserService.getCurrentUser()
                    .map(current -> current.id().equals(id))
                    .orElse(false);
            if (isSelf) {
                throw new IllegalArgumentException("You cannot deactivate your own account");
            }
            if (user.getRole() == UserRole.ADMIN
                    && user.getStatus() == UserStatus.ACTIVE
                    && userRepository.countByRoleAndStatus(UserRole.ADMIN, UserStatus.ACTIVE) <= 1) {
                throw new IllegalArgumentException("Cannot deactivate the last active administrator");
            }
        }
        user.setStatus(request.status());
        return StaffUserResponse.from(userRepository.saveAndFlush(user));
    }

    @Override
    @Transactional
    public StaffUserResponse resetPassword(Long id, ResetStaffPasswordRequest request) {
        AppUser user = findUser(id);
        PasswordPolicy.validateBcryptLength(request.newPassword());
        user.setPasswordHash(passwordEncoder.encode(request.newPassword()));
        return StaffUserResponse.from(userRepository.saveAndFlush(user));
    }

    private AppUser findUser(Long id) {
        return userRepository.findById(id)
                .orElseThrow(() -> new ResourceNotFoundException("Staff user not found with id: " + id));
    }

    private String normalizeEmail(String email) {
        return email.trim().toLowerCase(Locale.ROOT);
    }
}
