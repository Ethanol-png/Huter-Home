# hu-photo

Saves a copy of a picture without the details hidden in it: where it was taken,
with which camera and when. It reads JPEG, PNG and WebP.

Rules:

- The original is only read. A copy never replaces a file.
- Pictures are never decoded or compressed again, so they look the same.
- Each format has a list of what is **kept**. Everything else goes, including
  things this crate has never heard of. So do extra pictures and videos stored
  after the picture, such as the clip of a motion photo.
- The direction a picture should be turned is written back, alone.
- A file that can't be read all the way through is refused, not half cleaned.

The colour profile stays, so that colours don't change. A profile can name the
screen or camera it was made for. A JPEG from a camera set to Adobe RGB that has
no profile can look a little duller in its copy.
