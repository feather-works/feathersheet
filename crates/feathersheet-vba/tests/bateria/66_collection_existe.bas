' Collection: Add com chave e Before, item por posição e por chave, o teste "existe?" com On Error e Remove.
'@espera A1 = b
'@espera A2 = 3
'@espera A3 = segundo
'@espera A4 = TRUE
'@espera A5 = FALSE
'@espera A6 = 2
Sub Teste()
    Dim c As New Collection
    c.Add "primeiro", "a"
    c.Add "segundo", "s"
    c.Add "b", "x", Before:=1
    Range("A1").Value = c(1)
    Range("A2").Value = c.Count
    Range("A3").Value = c("s")
    Range("A4").Value = Existe(c, "a")
    Range("A5").Value = Existe(c, "zz")
    c.Remove "a"
    Range("A6").Value = c.Count
End Sub

Function Existe(col As Collection, chave As String) As Boolean
    Dim v As Variant
    On Error Resume Next
    v = col(chave)
    Existe = (Err.Number = 0)
    Err.Clear
End Function
