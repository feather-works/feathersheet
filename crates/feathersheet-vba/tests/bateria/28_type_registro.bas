' Type definido pelo usuário, preenchido e passado para uma função.
'@espera A1 = Ana
'@espera A2 = 5500
'@espera A3 = Ana (TI)
Private Type Funcionario
    Nome As String
    Setor As String
    Salario As Double
End Type

Function Rotulo(f As Funcionario) As String
    Rotulo = f.Nome & " (" & f.Setor & ")"
End Function

Sub Teste()
    Dim f As Funcionario
    f.Nome = "Ana"
    f.Setor = "TI"
    f.Salario = 5000
    f.Salario = f.Salario + 500
    Range("A1").Value = f.Nome
    Range("A2").Value = f.Salario
    Range("A3").Value = Rotulo(f)
End Sub
