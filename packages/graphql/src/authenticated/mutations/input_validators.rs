use async_graphql::InputObject;
use services::users;

#[derive(InputObject)]
pub struct SignUpInput {
    pub email: String,
    pub password: String,
}

impl From<SignUpInput> for users::SignUpInput {
    fn from(i: SignUpInput) -> Self {
        users::SignUpInput { email: i.email, password: i.password }
    }
}

#[derive(InputObject)]
pub struct SignInInput {
    pub email: String,
    pub password: String,
}

impl From<SignInInput> for users::SignInInput {
    fn from(i: SignInInput) -> Self {
        users::SignInInput { email: i.email, password: i.password }
    }
}

#[derive(InputObject)]
pub struct ChangePasswordInput {
    pub current_password: String,
    pub new_password: String,
}

impl From<ChangePasswordInput> for users::ChangePasswordInput {
    fn from(i: ChangePasswordInput) -> Self {
        users::ChangePasswordInput {
            current_password: i.current_password,
            new_password: i.new_password,
        }
    }
}

#[derive(InputObject)]
pub struct UpdateUserInput {
    pub email: String,
    pub display_name: Option<String>,
    pub bio: Option<String>,
}

impl From<UpdateUserInput> for users::UpdateUserInput {
    fn from(i: UpdateUserInput) -> Self {
        users::UpdateUserInput {
            email: i.email,
            display_name: i.display_name,
            bio: i.bio,
        }
    }
}
