import React from 'react'
import { BrowserRouter, Routes, Route, Navigate } from 'react-router-dom'
import { AppLayout } from './components/layout/AppLayout'
import { CustomerLayout } from './components/layout/CustomerLayout'
import { ProtectedRoute } from './components/auth/ProtectedRoute'
import { RoleRoute } from './components/auth/RoleRoute'

// Feature Pages
import { ProductListPage } from './features/products/ProductListPage'
import { CategoryListPage } from './features/categories/CategoryListPage'
import { BrandListPage } from './features/brands/BrandListPage'
import { SupplierListPage } from './features/suppliers/SupplierListPage'
import { InventoryListPage, InventoryHistoryPage } from './features/inventory'

// Routed pages
import { DashboardPage } from './pages/DashboardPage'
import { PurchasesPage } from './pages/PurchasesPage'
import { PurchaseCreatePage } from './pages/PurchaseCreatePage'
import { PurchaseDetailPage } from './pages/PurchaseDetailPage'
import { PurchaseEditPage } from './pages/PurchaseEditPage'
import { PosPage } from './pages/PosPage'
import { SalesPage } from './pages/SalesPage'
import { SaleDetailPage } from './pages/SaleDetailPage'
import { SaleEditPage } from './pages/SaleEditPage'
import { DuePaymentsPage } from './features/sales/DuePaymentsPage'
import { CustomerListPage } from './features/customers/CustomerListPage'
import { CustomerDetailPage } from './features/customers/CustomerDetailPage'
import { ReportsPage } from './pages/ReportsPage'
import { NotFoundPage } from './pages/NotFoundPage'
import { LoginPage } from './pages/LoginPage'
import { InitialSetupPage } from './pages/InitialSetupPage'
import { PhoneScannerPage } from './features/scanner/PhoneScannerPage'
import { CustomerHomePage } from './pages/CustomerHomePage'
import { StaffUsersPage } from './features/users/StaffUsersPage'
import { BackupsPage } from './features/backups/BackupsPage'
import type { UserRole } from './types'

const ADMIN_ROLES: readonly UserRole[] = ['ADMIN']
const MANAGEMENT_ROLES: readonly UserRole[] = ['ADMIN', 'INVENTORY_MANAGER']
const STAFF_ROLES: readonly UserRole[] = ['ADMIN', 'INVENTORY_MANAGER', 'CASHIER']

export const App: React.FC = () => {
  return (
    <BrowserRouter>
      <Routes>
        <Route path="/" element={<Navigate to="/home" replace />} />
        <Route path="/login" element={<LoginPage />} />
        <Route path="/setup" element={<InitialSetupPage />} />
        <Route path="/phone-scanner" element={<PhoneScannerPage />} />
        <Route element={<CustomerLayout />}>
          <Route path="/home" element={<CustomerHomePage />} />
        </Route>

        <Route element={<ProtectedRoute />}>
          <Route element={<AppLayout />}>
            <Route element={<RoleRoute allowedRoles={ADMIN_ROLES} />}>
              <Route path="/staff" element={<StaffUsersPage />} />
              <Route path="/backups" element={<BackupsPage />} />
            </Route>

            <Route element={<RoleRoute allowedRoles={MANAGEMENT_ROLES} />}>
              <Route path="/products" element={<ProductListPage />} />
              <Route path="/categories" element={<CategoryListPage />} />
              <Route path="/brands" element={<BrandListPage />} />
              <Route path="/inventory" element={<InventoryListPage />} />
              <Route path="/inventory/history" element={<InventoryHistoryPage />} />
              <Route path="/suppliers" element={<SupplierListPage />} />
              <Route path="/purchases" element={<PurchasesPage />} />
              <Route path="/purchases/new" element={<PurchaseCreatePage />} />
              <Route path="/purchases/:id" element={<PurchaseDetailPage />} />
              <Route path="/purchases/:id/edit" element={<PurchaseEditPage />} />
              <Route path="/reports" element={<ReportsPage />} />
            </Route>

            <Route element={<RoleRoute allowedRoles={STAFF_ROLES} />}>
              <Route path="/dashboard" element={<DashboardPage />} />
              <Route path="/sales/pos" element={<PosPage />} />
              <Route path="/sales" element={<SalesPage />} />
              <Route path="/sales/due-payments" element={<DuePaymentsPage />} />
              <Route path="/sales/:id" element={<SaleDetailPage />} />
              <Route path="/sales/:id/edit" element={<SaleEditPage />} />
              <Route path="/customers" element={<CustomerListPage />} />
              <Route path="/customers/:id" element={<CustomerDetailPage />} />
            </Route>
          </Route>
        </Route>
        <Route path="*" element={<NotFoundPage />} />
      </Routes>
    </BrowserRouter>
  )
}

export default App
